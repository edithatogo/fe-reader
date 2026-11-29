import { buildPostMessageEnvelope } from '../web-pwa/postmessage-client.mjs';

export function detectPdfUrls(urls) {
  return urls.filter((u) => typeof u === 'string' && /\.pdf($|\?)/i.test(u));
}

export function createInspectHandoff(url) {
  return buildPostMessageEnvelope({
    origin: 'browser-extension',
    operation: 'inspect',
    risk: 'read_only',
    payload: { source: 'embedded-pdf-link', url },
  });
}

export function createPlanWorkflowHandoff(workflowId) {
  return buildPostMessageEnvelope({
    origin: 'browser-extension',
    operation: 'plan_workflow',
    risk: 'plan_only',
    payload: { workflow_id: workflowId },
  });
}
