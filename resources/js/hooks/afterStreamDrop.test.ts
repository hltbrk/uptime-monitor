import { describe, expect, test, vi } from 'vite-plus/test';

import { afterStreamDrop } from './afterStreamDrop';

const answering = (response: Response) => vi.fn<typeof fetch>(async () => response);

describe('afterStreamDrop', () => {
    test('stops when the session is gone', async () => {
        expect(await afterStreamDrop('/dashboard/stream', answering(new Response(null, { status: 401 })))).toBe(
            'signed-out',
        );
    });

    test('retries a stream that answers, and closes the probe', async () => {
        const body = new ReadableStream({ start: () => undefined });
        const fetcher = answering(new Response(body, { status: 200 }));

        expect(await afterStreamDrop('/dashboard/stream', fetcher)).toBe('retry');
        expect(body.locked).toBe(false);
        await expect(body.getReader().closed).resolves.toBeUndefined();
    });

    test('retries a server error or an unreachable server', async () => {
        expect(await afterStreamDrop('/dashboard/stream', answering(new Response(null, { status: 502 })))).toBe(
            'retry',
        );
        const offline = vi.fn<typeof fetch>(async () => {
            throw new TypeError('Failed to fetch');
        });
        expect(await afterStreamDrop('/dashboard/stream', offline)).toBe('retry');
    });

    test('asks the way EventSource does, with the session cookie', async () => {
        const fetcher = answering(new Response(null, { status: 401 }));

        await afterStreamDrop('/dashboard/stream', fetcher);

        expect(fetcher).toHaveBeenCalledWith('/dashboard/stream', {
            headers: { Accept: 'text/event-stream' },
            credentials: 'same-origin',
        });
    });
});
