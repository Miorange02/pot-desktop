import test from 'node:test';
import assert from 'node:assert/strict';
import { completionUrl, presets, readChatStream, renderPrompt } from '../src/services/translate/openai/chat.js';

test('preserve full provider URLs and Azure query strings', () => {
    for (const { requestPath } of presets) assert.equal(completionUrl(requestPath, 'openai'), requestPath);
    const azure = 'https://example.org/deployment/chat/completions?api-version=2024';
    assert.equal(completionUrl(azure, 'azure'), azure);
});

test('append the API version exactly once', () => {
    for (const path of ['example.org', 'example.org/v1/', 'example.org/v1/chat/completions/']) {
        assert.equal(completionUrl(path, 'openai'), 'https://example.org/v1/chat/completions');
    }
});

test('preserve replacement tokens inside selected text', () => {
    const text = '$& $$ $from $to $detect';
    assert.equal(renderPrompt('$to $text', { text, to: '中文' }), '中文 ' + text);
});

function stream(input) {
    return new ReadableStream({
        start(controller) {
            for (const byte of new TextEncoder().encode(input)) controller.enqueue(Uint8Array.of(byte));
            controller.close();
        },
    });
}

const message = 'data: {"choices":[{"delta":{"content":"你好🙂"}}]}';
test('decode byte-split UTF-8, CRLF, usage and completion events', async () => {
    const results = [];
    const input = ': ping\r\n' + message + '\r\n\r\ndata: {"choices":[]}\ndata: [DONE]\n';
    assert.equal(await readChatStream(stream(input), (value) => results.push(value)), '你好🙂');
    assert.deepEqual(results, ['你好🙂_', '你好🙂']);
});

test('handle the last unterminated event and connection tests', async () => {
    assert.equal(await readChatStream(stream(message), () => {}), '你好🙂');
    assert.equal(await readChatStream(stream(message)), '[STREAM]');
});

test('reject empty, malformed and failed responses', async () => {
    await assert.rejects(readChatStream(stream('data: [DONE]')), /Empty/);
    await assert.rejects(readChatStream(stream('data: {')), SyntaxError);
    await assert.rejects(readChatStream(stream('data: {"error":{"message":"quota"}}')), /quota/);
});
