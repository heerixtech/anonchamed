const assert = require('node:assert/strict');
const path = require('node:path');

const [browserModule, chrome, build, origin, directPort, gatewayPort, torPid, gatewayPid] = process.argv.slice(2);
const { chromium } = require(browserModule);
const direct = `http://127.0.0.1:${directPort}`;
const gateway = `http://127.0.0.1:${gatewayPort}`;
const title = 'React through a Tor rendezvous';
const reply = 'Confirmed from a separate browser profile.';

async function check() {
  const browser = await chromium.launch({ executablePath: chrome, headless: true });
  const directRequests = [];
  const pageErrors = [];
  async function openProfile(publish) {
    const context = await browser.newContext();
    const page = await context.newPage();
    page.setDefaultTimeout(35_000);
    page.on('request', (request) => {
      if (new URL(request.url()).origin === direct) directRequests.push(request.url());
    });
    page.on('pageerror', (error) => pageErrors.push(String(error)));
    await page.goto(origin);
    await page.locator('#root .shell').waitFor();
    await openNodes(page);
    const nodes = page.getByRole('dialog', { name: 'Network nodes' });
    await nodes.getByLabel('Endpoint', { exact: true }).fill(direct);
    await nodes.getByRole('button', { name: 'Add node' }).click();
    await nodes.getByLabel('Endpoint', { exact: true }).fill(gateway);
    await nodes.getByLabel('This endpoint is a local Tor onion gateway').check();
    if (publish) await nodes.getByLabel('Allow publishing signed posts to this node').check();
    await nodes.getByRole('button', { name: 'Add node' }).click();
    await nodes.getByLabel('Use onion gateways only').check();
    await page.keyboard.press('Escape');
    return page;
  }

  function openNodes(page) {
    return page.getByRole('navigation', { name: 'Workspace' }).getByRole('button', { name: 'Network nodes' }).click();
  }

  async function sync(page, result) {
    await openNodes(page);
    const nodes = page.getByRole('dialog', { name: 'Network nodes' });
    assert(await nodes.getByLabel('Use onion gateways only').isChecked());
    await nodes.getByRole('button', { name: 'Sync now' }).click();
    await nodes.getByText(result).waitFor();
    await page.keyboard.press('Escape');
  }

  try {
    const publisher = await openProfile(true);
    const reader = await openProfile(true);
    await publisher.getByRole('button', { name: 'New thread', exact: true }).click();
    const composer = publisher.getByRole('dialog', { name: 'New thread' });
    await composer.getByLabel('Title').fill(title);
    await composer.getByPlaceholder('What’s on your mind?').fill('Synthetic content for the isolated Tor test.');
    await composer.locator('input[type=file]').setInputFiles(path.join(build, 'blue-hour-station.webp'));
    await composer.getByAltText('Compressed preview').waitFor();
    await composer.getByRole('button', { name: 'Post thread' }).click();
    await composer.waitFor({ state: 'hidden' });
    await sync(publisher, '1 new · 1 shared');

    await sync(reader, '2 new · 0 shared');
    const image = reader.getByAltText(`Attachment for ${title}`);
    await image.waitFor();
    await reader.waitForFunction((alt) => Array.from(document.images).some(
      (image) => image.alt === alt && image.naturalWidth > 0 && image.src.startsWith('blob:'),
    ), `Attachment for ${title}`);
    await reader.getByRole('button', { name: `Open replies for ${title}` }).click();
    const thread = reader.getByRole('dialog', { name: title });
    await thread.getByPlaceholder('Join the conversation…').fill(reply);
    await thread.getByRole('button', { name: 'Post reply' }).click();
    await thread.getByText(reply, { exact: true }).waitFor();
    await reader.keyboard.press('Escape');
    await sync(reader, '0 new · 1 shared');
    await sync(publisher, '0 new · 0 shared');
    await publisher.getByRole('button', { name: `Open replies for ${title}` }).click();
    await publisher.getByRole('dialog', { name: title }).getByText(reply, { exact: true }).waitFor();
    await publisher.keyboard.press('Escape');
    console.log('React profiles exchanged a signed post, rendered WebP, and a signed reply through Tor.');

    process.kill(Number(torPid));
    await sync(reader, 'No onion gateways could reach their nodes.');
    assert.equal((await fetch(`${gateway}/v1/route`)).status, 200);
    process.kill(Number(gatewayPid));
    await sync(publisher, 'No onion gateways could reach their nodes.');
    const index = await fetch(`${direct}/v1/index`).then((response) => response.json());
    assert(index.some((entry) => entry.kind === 'post'));
    assert(index.some((entry) => entry.kind === 'comment'));
    assert.deepEqual(directRequests, []);
    assert.deepEqual(pageErrors, []);
    console.log('Tor client and gateway outages failed closed with zero direct browser requests. The backend remained reachable.');
  } finally {
    await browser.close();
  }
}

check().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
