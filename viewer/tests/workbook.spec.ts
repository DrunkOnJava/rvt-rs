import { expect, test } from '@playwright/test';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

// The Schedule panel's Download Excel workbook writes the workbook in the tab,
// from the already-decoded model and the file the page holds
// (viewer/src/workbook-worker.ts). Nothing is uploaded or fetched for it.

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const source = resolveSamplePath();
const sampleTest = source === null ? test.skip : test;

function resolveSamplePath(): string | null {
  const candidates = [
    process.env.RVT_VIEWER_SAMPLE,
    path.resolve(__dirname, '../public/demos/Revit_IFC5_Einhoven.rvt'),
    path.resolve(__dirname, '../../_project_corpus/Revit/Revit_IFC5_Einhoven.rvt'),
  ].filter((candidate): candidate is string => Boolean(candidate));
  for (const candidate of candidates) {
    const resolved = path.isAbsolute(candidate) ? candidate : path.resolve(process.cwd(), candidate);
    if (fs.existsSync(resolved)) return resolved;
  }
  return null;
}

sampleTest(
  'Download Excel workbook downloads a workbook made in the tab with no request',
  async ({ page }) => {
    test.setTimeout(300_000);
    await page.goto('/');
    await expect(page.locator('#status')).toHaveText(/Ready/);
    await expect(page.locator('#download-workbook')).toBeDisabled();

    await page.locator('#file-input').setInputFiles(source!);
    await expect(page.locator('#status')).toHaveText(/Loaded/, { timeout: 300_000 });
    await expect(page.locator('#download-workbook')).toBeEnabled();

    // Every request after the file is open, the worker's included, is recorded.
    const requests: string[] = [];
    await page.context().route('**/*', async (route) => {
      requests.push(route.request().url());
      await route.abort('internetdisconnected');
    });
    page.on('request', (request) => requests.push(request.url()));
    await page.context().setOffline(true);

    const [workbook] = await Promise.all([
      page.waitForEvent('download'),
      page.locator('#download-workbook').click(),
    ]);
    expect(workbook.suggestedFilename()).toMatch(/\.xlsx$/);
    const bytes = fs.readFileSync((await workbook.path())!);
    expect(bytes.subarray(0, 2).toString('latin1')).toBe('PK');
    expect(bytes.length).toBeGreaterThan(2);
    expect(
      requests.filter((url) => /^https?:/.test(url)),
      'requests made for the workbook',
    ).toEqual([]);
  },
);
