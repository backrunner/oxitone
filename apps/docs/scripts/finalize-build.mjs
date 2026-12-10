import { copyFile } from 'node:fs/promises';

// Workers Static Assets serves build/404.html with HTTP 404 at any unknown path depth.
await copyFile(new URL('../build/404/index.html', import.meta.url), new URL('../build/404.html', import.meta.url));
console.log('Prepared static build/404.html.');
