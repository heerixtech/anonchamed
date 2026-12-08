use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    str::FromStr,
};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContentId(pub [u8; 32]);

impl ContentId {
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }
}

impl fmt::Display for ContentId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&hex::encode(self.0))
    }
}

impl FromStr for ContentId {
    type Err = hex::FromHexError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut bytes = [0; 32];
        hex::decode_to_slice(text.strip_prefix("0x").unwrap_or(text), &mut bytes)?;
        Ok(Self(bytes))
    }
}

pub struct Store {
    root: PathBuf,
    objects: PathBuf,
    ids: HashSet<ContentId>,
    used: u64,
    capacity: u64,
    max_objects: usize,
    pub max_object_bytes: usize,
    _lock: File,
}

impl Store {
    pub fn open(
        root: &Path,
        capacity: u64,
        max_objects: usize,
        max_object_bytes: usize,
    ) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("store.lock"))?;
        lock.try_lock().map_err(io::Error::other)?;
        let objects = root.join("objects");
        fs::create_dir_all(&objects)?;
        let mut ids = HashSet::new();
        let mut used = 0u64;
        for entry in fs::read_dir(&objects)? {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|name| {
                let id = name.parse::<ContentId>().ok()?;
                (id.to_string() == name).then_some(id)
            }) else {
                continue;
            };
            let bytes = read_bounded(&entry.path(), max_object_bytes)?;
            if ContentId::of(&bytes) != id {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("corrupt object {id}"),
                ));
            }
            used = used
                .checked_add(bytes.len() as u64)
                .ok_or_else(storage_full)?;
            ids.insert(id);
            if ids.len() > max_objects || used > capacity {
                return Err(storage_full());
            }
        }
        Ok(Self {
            root: root.to_owned(),
            objects,
            ids,
            used,
            capacity,
            max_objects,
            max_object_bytes,
            _lock: lock,
        })
    }

    pub fn ids(&self) -> impl Iterator<Item = ContentId> + '_ {
        self.ids.iter().copied()
    }

    pub(crate) fn usage(&self) -> (usize, u64) {
        (self.ids.len(), self.used)
    }

    pub fn contains(&self, id: ContentId) -> bool {
        self.ids.contains(&id)
    }

    pub fn get(&self, id: ContentId) -> io::Result<Option<Vec<u8>>> {
        if !self.contains(id) {
            return Ok(None);
        }
        let bytes = read_bounded(&self.objects.join(id.to_string()), self.max_object_bytes)?;
        if ContentId::of(&bytes) != id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "stored bytes do not match the content ID",
            ));
        }
        Ok(Some(bytes))
    }

    pub fn put(&mut self, id: ContentId, bytes: &[u8]) -> io::Result<()> {
        if bytes.len() > self.max_object_bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "object exceeds the size limit",
            ));
        }
        if ContentId::of(bytes) != id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "received bytes do not match the content ID",
            ));
        }
        if self.contains(id) {
            self.get(id)?;
            return Ok(());
        }
        let new_size = self
            .used
            .checked_add(bytes.len() as u64)
            .ok_or_else(storage_full)?;
        if self.ids.len() == self.max_objects || new_size > self.capacity {
            return Err(storage_full());
        }
        write_new_file(&self.objects.join(id.to_string()), bytes)?;
        self.ids.insert(id);
        self.used = new_size;
        Ok(())
    }

    pub fn identity(&self) -> anyhow::Result<libp2p::identity::Keypair> {
        let path = self.root.join("identity.key");
        match read_bounded(&path, 4096) {
            Ok(bytes) => Ok(libp2p::identity::Keypair::from_protobuf_encoding(&bytes)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let key = libp2p::identity::Keypair::generate_ed25519();
                write_new_file(&path, &key.to_protobuf_encoding()?)?;
                Ok(key)
            }
            Err(error) => Err(error.into()),
        }
    }
}

fn storage_full() -> io::Error {
    io::Error::new(io::ErrorKind::StorageFull, "storage quota exceeded")
}

pub fn read_bounded(path: &Path, max_bytes: usize) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a regular file",
        ));
    }
    let mut bytes = Vec::new();
    file.take(max_bytes as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "object exceeds the size limit",
        ));
    }
    Ok(bytes)
}

pub fn write_new_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_digests_and_enforces_quotas_after_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let id = ContentId::of(b"abc");
        let mut store = Store::open(dir.path(), 3, 2, 3).unwrap();
        assert!(Store::open(dir.path(), 3, 2, 3).is_err());
        assert!(store.put(id, b"def").is_err());
        assert!(store.put(ContentId::of(b"long"), b"long").is_err());
        assert!(!store.contains(id));
        store.put(id, b"abc").unwrap();
        store.put(id, b"abc").unwrap();
        let peer = store.identity().unwrap().public().to_peer_id();
        drop(store);

        let mut store = Store::open(dir.path(), 3, 2, 3).unwrap();
        assert_eq!(store.identity().unwrap().public().to_peer_id(), peer);
        assert_eq!(store.get(id).unwrap().unwrap(), b"abc");
        assert_eq!(
            store.put(ContentId::of(b"d"), b"d").unwrap_err().kind(),
            io::ErrorKind::StorageFull
        );
        store.put(ContentId::of(b""), b"").unwrap();
        fs::write(store.objects.join(id.to_string()), b"bad").unwrap();
        assert!(store.get(id).is_err());
        drop(store);
        assert!(Store::open(dir.path(), 3, 2, 3).is_err());
    }

    #[test]
    fn limits_object_count_independently_of_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path(), 10, 1, 5).unwrap();
        store.put(ContentId::of(b""), b"").unwrap();
        assert!(store.put(ContentId::of(b"a"), b"a").is_err());
    }
}
