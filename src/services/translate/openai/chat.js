export const presets = [
    { name: 'OpenAI', requestPath: 'https://api.openai.com/v1/chat/completions', model: 'gpt-4o-mini' },
    { name: 'DeepSeek', requestPath: 'https://api.deepseek.com/chat/completions', model: 'deepseek-v4-flash' },
    {
        name: 'Qwen',
        requestPath: 'https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions',
        model: 'qwen-plus',
    },
    { name: 'Moonshot', requestPath: 'https://api.moonshot.cn/v1/chat/completions', model: 'moonshot-v1-8k' },
];

export function completionUrl(path, service) {
    const url = new URL(/^https?:\/\//i.test(path) ? path : 'https://' + path);
    if (service === 'openai') {
        const base = url.pathname.replace(/\/+$/, '');
        if (base.endsWith('/chat/completions')) url.pathname = base;
        else url.pathname = base + (/\/v\d+$/.test(base) ? '' : '/v1') + '/chat/completions';
    }
    return url.href;
}

export function renderPrompt(template, values) {
    return template.replace(/\$(text|from|to|detect)/g, (_, key) => values[key] ?? '');
}

export async function readChatStream(body, setResult) {
    const reader = body.getReader();
    const decoder = new TextDecoder();
    let buffer = '';
    let target = '';
    let done = false;
    try {
        while (!done) {
            const chunk = await reader.read();
            done = chunk.done;
            buffer += decoder.decode(chunk.value, { stream: !done });
            const lines = buffer.split(/\r?\n/);
            buffer = done ? '' : lines.pop();
            for (const line of lines) {
                if (!line.startsWith('data:')) continue;
                const data = line.slice(5).trim();
                if (!data) continue;
                if (data === '[DONE]') {
                    done = true;
                    break;
                }
                const event = JSON.parse(data);
                if (event.error) throw new Error(event.error.message || 'Translation failed');
                const content = event.choices?.[0]?.delta?.content;
                if (!content) continue;
                if (!setResult) return '[STREAM]';
                target += content;
                setResult(target + '_');
            }
        }
        if (!target.trim()) throw new Error('Empty translation');
        setResult(target.trim());
        return target.trim();
    } finally {
        await reader.cancel().catch(() => {});
        reader.releaseLock();
    }
}
