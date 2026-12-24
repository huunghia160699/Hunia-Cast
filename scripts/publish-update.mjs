// Run manually after a signed candidate has been built and tested on Windows.
import { put } from '@vercel/blob';
import { readFile } from 'node:fs/promises';
import { basename } from 'node:path';
import { createHash } from 'node:crypto';
const [installer, signatureFile] = process.argv.slice(2);
if (!installer || !signatureFile || !process.env.BLOB_READ_WRITE_TOKEN || process.env.HUNIA_CAST_CONFIRM_PUBLISH !== 'YES') {
  throw new Error('Usage: HUNIA_CAST_CONFIRM_PUBLISH=YES npm run publish:update -- <signed-installer.exe> <installer.exe.sig>; set BLOB_READ_WRITE_TOKEN');
}
const pkg = JSON.parse(await readFile(new URL('../package.json', import.meta.url), 'utf8'));
if (!/^\d+\.\d+\.\d+-alpha(?:\.\d+)?$/.test(pkg.version) || !installer.toLowerCase().endsWith('.exe')) throw new Error('Expected an alpha NSIS exe');
const signature = (await readFile(signatureFile, 'utf8')).trim();
if (!signature || signature.length > 32768) throw new Error('Missing or invalid signature');
const data = await readFile(installer);
if (data.subarray(0,2).toString() !== 'MZ') throw new Error('Not a Windows executable');
const expected = process.env.HUNIA_CAST_UPDATE_BASE_URL;
if (!expected || !/^https:\/\/[a-z0-9-]+\.public\.blob\.vercel-storage\.com\/?$/i.test(expected)) throw new Error('Expected Vercel Blob public origin');
const sha = createHash('sha256').update(data).digest('hex').slice(0,16);
const file = await put('hunia-cast/alpha/'+pkg.version+'/'+sha+'-'+basename(installer), data, { access: 'public', addRandomSuffix: false });
if (new URL(file.url).origin !== new URL(expected).origin) throw new Error('Artifact store differs from configured updater origin; manifest not published');
const manifest = { version: pkg.version, notes: 'Hunia Cast '+pkg.version, pub_date: new Date().toISOString(), platforms: { 'windows-x86_64': { signature, url: file.url } } };
const latest=await put('hunia-cast/alpha/latest.json', JSON.stringify(manifest,null,2), { access:'public', contentType:'application/json', addRandomSuffix:false, allowOverwrite:true, cacheControlMaxAge:60 });
console.log('Published manifest:', latest.url);
