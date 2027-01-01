import type { Preferences } from './preferences.ts';

export function read<T>(key: string, defaultValue: T): T {
    try {
        const value = JSON.parse(localStorage.getItem(key) || 'null');
        if (value && typeof value === 'object' && Array.isArray(defaultValue) === Array.isArray(value)) return value;
    } catch {
        /* Ignore unparseable local data without erasing it. */
    }
    return defaultValue;
}

// Keep the overlay independent of the translation catalog and its migrations.
export function capturePreferences(stored = read<Record<string, unknown>>('preferences', {})) {
    const mode = stored.extractionMode;
    const vision = stored.vision;
    return {
        extractionMode: mode === 'custom' || mode === 'plugin' ? mode : 'system',
        ocrLanguage: typeof stored.ocrLanguage === 'string' ? stored.ocrLanguage : 'auto',
        ocrPlugin: typeof stored.ocrPlugin === 'string' ? stored.ocrPlugin : '',
        pluginLanguage: typeof stored.pluginLanguage === 'string' ? stored.pluginLanguage : 'auto',
        network: typeof stored.network === 'string' ? stored.network : 'system',
        shade: typeof stored.shade === 'number' ? Math.max(0.2, Math.min(0.8, stored.shade)) : 0.48,
        vision:
            vision && typeof vision === 'object' && !Array.isArray(vision)
                ? (vision as Preferences['vision'])
                : undefined,
        configs: (stored.configs ?? {}) as Preferences['configs'],
    } satisfies Partial<Preferences>;
}
