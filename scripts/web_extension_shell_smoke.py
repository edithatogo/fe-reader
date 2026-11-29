#!/usr/bin/env python3
"""Verify Web/PWA & Browser Extension scaffolds and execute Node ESM contract tests."""
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
REQUIRED = [
    "apps/web-pwa/manifest.webmanifest",
    "apps/web-pwa/index.html",
    "apps/web-pwa/postmessage-client.mjs",
    "apps/browser-extension/manifest.json",
    "apps/browser-extension/handoff.mjs",
]
for rel in REQUIRED:
    if not (ROOT / rel).exists():
        raise SystemExit(f"missing web/extension file: {rel}")

ext_manifest = json.loads((ROOT / "apps/browser-extension/manifest.json").read_text(encoding="utf-8"))
if ext_manifest.get("permissions") != ["activeTab"]:
    raise SystemExit("browser extension permissions must stay minimal (activeTab)")

node_test = """
import assert from 'node:assert/strict';
import { buildPostMessageEnvelope, validatePostMessageEnvelope, searchDecodedText } from './apps/web-pwa/postmessage-client.mjs';
import { detectPdfUrls, createInspectHandoff, createPlanWorkflowHandoff } from './apps/browser-extension/handoff.mjs';

const env = buildPostMessageEnvelope({ origin: 'web-local', operation: 'inspect', payload: { document_ref: 'user-granted-file-handle' } });
assert.equal(env.risk, 'read_only');

assert.throws(() => validatePostMessageEnvelope({
  fe_reader_protocol: '0.1',
  message_id: '1',
  origin: 'browser-extension',
  operation: 'apply_patch',
  risk: 'plan_only',
  payload: {},
}));

assert.deepEqual(searchDecodedText('Fe Reader Fixture', 'reader'), [3]);
assert.deepEqual(detectPdfUrls(['https://example.org/a.pdf', 'https://example.org/b.html']), ['https://example.org/a.pdf']);
assert.equal(createInspectHandoff('https://example.org/a.pdf').risk, 'read_only');
assert.equal(createPlanWorkflowHandoff('review.extract_metadata').risk, 'plan_only');
console.log('web/extension node smoke: ok');
"""
res = subprocess.run(["node", "--input-type=module", "-e", node_test], cwd=ROOT)
if res.returncode != 0:
    raise SystemExit(res.returncode)

for script in ("scripts/web_postmessage_contract_smoke.py", "scripts/browser_extension_contract_smoke.py"):
    r = subprocess.run([sys.executable, str(ROOT / script)], cwd=ROOT)
    if r.returncode != 0:
        raise SystemExit(r.returncode)

print("web/extension shell smoke: ok")
