// Serve the desktop workspace UI locally with sample data and no native bridge.
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {context} from 'esbuild';

const browser = new URL('../browser/', import.meta.url);
const port = Number(process.env.DARKWOLF_PREVIEW_PORT || 4173);
if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error('Invalid preview port');
const bundle = await context({
  entryPoints:[fileURLToPath(new URL('status.ts', browser))],
  write:false, bundle:true, format:'esm',
  plugins:[{name:'sample-bridge', setup(builder) {
    builder.onResolve({filter:/^\.\/overview\.mojom-webui\.js$/}, () => ({path:'bridge', namespace:'sample'}));
    builder.onLoad({filter:/.*/, namespace:'sample'}, () => ({
      contents:'export const TabOverview = {getRemote: () => window.darkwolfPreview};',
    }));
  }}],
});

const server = createServer(async (req, res) => {
  res.setHeader('Cache-Control', 'no-store');
  res.setHeader('X-Content-Type-Options', 'nosniff');
  res.setHeader('Content-Security-Policy', "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' blob: data:; base-uri 'none'; frame-ancestors 'none'");
  if (req.method !== 'GET') { res.writeHead(405).end(); return; }
  try {
    const path = new URL(req.url || '/', 'http://127.0.0.1').pathname;
    let body, type;
    if (path === '/' || path === '/index.html') {
      body = (await readFile(new URL('index.html', browser), 'utf8'))
        .replace('Local workspace', 'Sample preview')
        .replace('<script type="module" src="status.js">', '<script src="/preview-bridge.js"></script>\n  <script type="module" src="status.js">');
      type = 'text/html; charset=utf-8';
    } else if (path === '/status.css') {
      body = await readFile(new URL('status.css', browser));
      type = 'text/css; charset=utf-8';
    } else if (path === '/status.js') {
      body = (await bundle.rebuild()).outputFiles[0].contents;
      type = 'text/javascript; charset=utf-8';
    } else if (path === '/preview-bridge.js') {
      body = await readFile(new URL('spatial-preview-bridge.js', import.meta.url));
      type = 'text/javascript; charset=utf-8';
    } else if (path === '/favicon.ico') {
      res.writeHead(204).end(); return;
    } else { res.writeHead(404).end(); return; }
    res.writeHead(200, {'Content-Type':type}).end(body);
  } catch (error) {
    console.error(error);
    res.writeHead(500).end('Preview build failed. Check the server log.');
  }
});
server.on('error', async error => {
  console.error(error.message);
  await bundle.dispose();
  process.exitCode = 1;
});
server.listen(port, '127.0.0.1', () => console.log(`Darkwolf sample preview at http://127.0.0.1:${port}/`));
process.on('SIGINT', () => server.close(() => { void bundle.dispose(); }));
