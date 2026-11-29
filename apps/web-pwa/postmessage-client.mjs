const ALLOWED_ORIGINS = new Set(['browser-extension', 'web-local', 'self-hosted']);
const ALLOWED_OPERATIONS = new Set([
  'open',
  'inspect',
  'plan_workflow',
  'plan_redaction',
  'plan_conversion',
]);
const ALLOWED_RISKS = new Set(['read_only', 'plan_only']);

export function validatePostMessageEnvelope(envelope) {
  if (!envelope || typeof envelope !== 'object') {
    throw new Error('envelope must be an object');
  }
  if (envelope.fe_reader_protocol !== '0.1') {
    throw new Error(`unsupported protocol: ${envelope.fe_reader_protocol}`);
  }
  if (!ALLOWED_ORIGINS.has(envelope.origin)) {
    throw new Error(`disallowed origin: ${envelope.origin}`);
  }
  if (!ALLOWED_OPERATIONS.has(envelope.operation)) {
    throw new Error(`disallowed operation: ${envelope.operation}`);
  }
  if (!ALLOWED_RISKS.has(envelope.risk)) {
    throw new Error(`disallowed risk: ${envelope.risk}`);
  }
  if (envelope.operation === 'open' || envelope.operation === 'inspect') {
    if (envelope.risk !== 'read_only') {
      throw new Error('open/inspect must use read_only risk');
    }
  } else if (envelope.risk !== 'plan_only') {
    throw new Error('workflow/redaction/conversion must remain plan_only');
  }
  if (!envelope.payload || typeof envelope.payload !== 'object') {
    throw new Error('payload must be an object');
  }
  return envelope;
}

export function buildPostMessageEnvelope({
  origin = 'web-local',
  operation = 'inspect',
  risk = operation === 'open' || operation === 'inspect' ? 'read_only' : 'plan_only',
  payload = {},
  messageId = crypto.randomUUID(),
}) {
  return validatePostMessageEnvelope({
    fe_reader_protocol: '0.1',
    message_id: messageId,
    origin,
    operation,
    risk,
    payload,
  });
}

export function searchDecodedText(text, query) {
  if (!query) return [];
  const lowerText = text.toLowerCase();
  const lowerQuery = query.toLowerCase();
  const offsets = [];
  let idx = 0;
  while ((idx = lowerText.indexOf(lowerQuery, idx)) !== -1) {
    offsets.push(idx);
    idx += lowerQuery.length;
  }
  return offsets;
}
