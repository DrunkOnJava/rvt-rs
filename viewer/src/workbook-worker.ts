/*
 * Writes the open model as an Excel workbook (.xlsx), in a worker of its own
 * and then ends.
 *
 * The page opens this worker when Download Excel workbook is clicked and
 * terminates it as soon as it has answered, or when another file is opened
 * first. The worker that opened the file (worker.ts) is not asked: writing the
 * workbook reads the file's saved parameters, a pass over the file that blocks
 * its worker, and the wasm linear memory of an instance only grows. A worker
 * that is ended gives every byte of both back, and the file is read again from
 * the `File` the page already holds, so nothing of it stays resident beyond
 * what the page held before this existed.
 *
 * Clicking the button makes no request. This script is bundled into the page's
 * own (`?worker&inline`: the worker starts from a blob URL the page makes,
 * which the Content-Security-Policy's `worker-src` allows with `blob:`), so
 * there is no chunk to fetch; and the decoder's wasm arrives already compiled,
 * the module worker.ts compiled at the open, so `initSync` starts it from
 * memory and nothing is fetched. A page taken offline after it has loaded still
 * writes workbooks.
 *
 * Protocol:
 *   main → worker: { type: 'workbook', file: File, model, options,
 *                    module: WebAssembly.Module, lock: string | null,
 *                    limits?: OpenLimitsOptions }
 *                  `model` is the exported model, as `scheduleCsv` takes it;
 *                  `options` is `{ unit?: "m" | "ft", title?: string }` or null;
 *                  `limits` are the ones the file was opened under; `lock`
 *                  names a Web Lock the worker holds for as long as it lives,
 *                  so that the page learns the worker has gone without
 *                  answering (a worker the browser ended raises no event).
 *   worker → main: { type: 'started' } once the lock is held
 *   worker → main: { type: 'result', bytes: Uint8Array }
 *                  `bytes` is what the `workbookXlsx` binding returns.
 *   worker → main: { type: 'error', message, outOfMemory }
 */

import { initSync, workbookXlsx } from '../pkg/rvt.js';
import { PANIC_PREFIX, outOfMemory } from './wasm-failure';

interface OpenLimitsOptions {
  largeModel?: boolean;
  maxStreamBytes?: number;
  maxInflateBytes?: number;
}

/** How `workbookXlsx` writes a workbook (rvt-wasm/src/lib.rs). */
interface WorkbookOptions {
  unit?: 'm' | 'ft';
  title?: string;
}

interface WorkbookMsg {
  type: 'workbook';
  file: File;
  model: object;
  options: WorkbookOptions | null;
  module: WebAssembly.Module;
  lock: string | null;
  limits?: OpenLimitsOptions;
}

const send = (msg: unknown): void => {
  (self as unknown as { postMessage: (m: unknown) => void }).postMessage(msg);
};

// The panic hook the bindings install writes `rvt-rs wasm panic: <info>` to
// `console.error` before the trap, as worker.ts reads it.
let lastPanic: string | null = null;
const nativeConsoleError = console.error.bind(console);
console.error = (...args: unknown[]): void => {
  const first = args[0];
  if (typeof first === 'string' && first.startsWith(PANIC_PREFIX)) lastPanic = first;
  nativeConsoleError(...args);
};

/** Takes the lock and never lets go: the browser releases it when this worker ends, for any reason. */
function holdLock(name: string): Promise<void> {
  return new Promise<void>((held) => {
    void navigator.locks.request(name, () => {
      held();
      return new Promise<never>(() => {});
    });
  });
}

self.addEventListener('message', async (ev: MessageEvent<WorkbookMsg>) => {
  const msg = ev.data;
  if (msg.type !== 'workbook') return;
  try {
    if (msg.lock !== null && typeof navigator !== 'undefined' && navigator.locks) {
      await holdLock(msg.lock);
    }
    send({ type: 'started' });
    initSync({ module: msg.module });
    const bytes = new Uint8Array(await msg.file.arrayBuffer());
    lastPanic = null;
    const xlsx = workbookXlsx(bytes, msg.model, msg.options ?? null, msg.limits ?? null);
    send({ type: 'result', bytes: xlsx });
  } catch (err) {
    const raw = err instanceof Error ? err.message : String(err);
    send({
      type: 'error',
      message: lastPanic ?? raw,
      outOfMemory: outOfMemory(err, lastPanic),
    });
  }
});
