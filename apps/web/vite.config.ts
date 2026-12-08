import { createHash } from 'node:crypto';
import { readFile, readdir, writeFile } from 'node:fs/promises';
import { join, relative, resolve } from 'node:path';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig, type Plugin } from 'vite';

function offlineShell(): Plugin {
  let outputDirectory: string;
  return {
    name: 'anonchamed-offline-shell',
    apply: 'build',
    configResolved(config) {
      outputDirectory = resolve(config.root, config.build.outDir);
    },
    async closeBundle() {
      const worker = await readFile(new URL('./src/service-worker.js', import.meta.url), 'utf8');
      const files = (await readdir(outputDirectory, { recursive: true, withFileTypes: true }))
        .filter((entry) => entry.isFile())
        .map((entry) => relative(outputDirectory, join(entry.parentPath, entry.name)).replaceAll('\\', '/'))
        .filter((file) => file !== 'service-worker.js')
        .sort();
      const hash = createHash('sha256').update(worker).update(JSON.stringify(files));
      for (const file of files) hash.update(await readFile(join(outputDirectory, file)));
      const manifest = { version: hash.digest('hex'), files };
      await writeFile(join(outputDirectory, 'service-worker.js'), `const shell = ${JSON.stringify(manifest)};\n${worker}`);
    }
  };
}

export default defineConfig({
  base: './',
  publicDir: 'static',
  build: { outDir: 'build' },
  plugins: [tailwindcss(), react(), offlineShell()]
});
