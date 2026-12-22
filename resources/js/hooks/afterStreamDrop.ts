export type AfterDrop = 'signed-out' | 'retry';

/**
 * What to do once an event stream has dropped. EventSource hides the status of a failed connection,
 * so ask the server once with fetch: 401 means the session is gone and retrying can never help.
 * Anything else, including a server that can't be reached, is worth another try.
 */
export async function afterStreamDrop(url: string, fetcher: typeof fetch = fetch): Promise<AfterDrop> {
    try {
        const response = await fetcher(url, { headers: { Accept: 'text/event-stream' }, credentials: 'same-origin' });
        // A working stream never ends; close it so the probe doesn't hold a second connection open.
        void response.body?.cancel();

        return response.status === 401 ? 'signed-out' : 'retry';
    } catch {
        return 'retry';
    }
}
