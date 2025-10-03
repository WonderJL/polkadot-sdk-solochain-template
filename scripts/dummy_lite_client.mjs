#!/usr/bin/env node
import { randomBytes, randomUUID } from 'node:crypto';

const args = process.argv.slice(2);
const rpcUrlArgIndex = args.indexOf('--rpc-url');
const rpcUrl =
  rpcUrlArgIndex !== -1 && args[rpcUrlArgIndex + 1]
    ? args[rpcUrlArgIndex + 1]
    : 'http://127.0.0.1:62542';

const timestamp = Date.now();
const walletAddress = '0x1042bC51eeC2C23890EEbC30f32E3768d4C151a8';
const cid = 'bafy8085a1e582f9884e20b4';

function asciiBytes(str) {
  return Array.from(Buffer.from(str, 'utf8'));
}

const hashSource = Array.from(randomBytes(16));

const body = {
  jsonrpc: '2.0',
  id: randomUUID(),
  method: 'userStorage_upsertUserData_lite',
  params: [
    walletAddress,
    {
      signed_message: {
        cid: asciiBytes(cid),
        updated_fields: ['givenName', 'email'],
        timestamp,
      },
      signature: Array(64).fill(0),
      hash_source: hashSource,
    },
  ],
};

console.log('⚙ RPC URL:', rpcUrl);
console.log('⚙ Request payload:', JSON.stringify(body, null, 2));

const response = await fetch(rpcUrl, {
  method: 'POST',
  headers: {
    'Content-Type': 'application/json',
    'x-request-id': body.id,
    'x-trinity-client': 'dummy-lite-script',
  },
  body: JSON.stringify(body),
});

console.log('⚙ HTTP status:', response.status, response.statusText);
const text = await response.text();
console.log('✔ Response payload:', text);

if (!response.ok) {
  console.error('❌ Request failed');
  process.exit(1);
}

try {
  const json = JSON.parse(text);
  if (json.error) {
    console.error('❌ JSON-RPC error:', json.error);
    process.exit(1);
  }
  console.log('🎉 JSON-RPC result:', JSON.stringify(json.result, null, 2));
} catch (error) {
  console.warn('⚠️ Failed to parse JSON response:', error);
}
