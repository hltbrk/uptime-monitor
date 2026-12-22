import { router } from '@inertiajs/react';
import { useEventStream } from '@laravel/stream-react';
import { useCallback, useEffect, useRef, useState } from 'react';

import type { CheckCompleted, Monitor } from '../types/monitor';
import { afterStreamDrop } from './afterStreamDrop';

export type LiveState = 'connecting' | 'live' | 'reconnecting' | 'signed-out';

const STREAM_URL = '/dashboard/stream';
const RETRY_MS = 5000;

const time = (value: string | null | undefined) => (value ? Date.parse(value) : 0);

function apply(monitor: Monitor, update: CheckCompleted): Monitor {
    if (monitor.id !== update.monitor_id || time(monitor.last_checked_at) >= time(update.checked_at)) {
        return monitor;
    }
    const { monitor_id: _, status, ...latest_check } = update;

    return { ...monitor, status, last_checked_at: update.checked_at, latest_check };
}

/** Keep whichever side saw the later check: a reload's query can be older than an update already applied. */
function merge(loaded: Monitor[], current: Monitor[]): Monitor[] {
    return loaded.map((monitor) => {
        const seen = current.find((other) => other.id === monitor.id);

        return seen && time(seen.last_checked_at) > time(monitor.last_checked_at)
            ? {
                  ...monitor,
                  status: seen.status,
                  last_checked_at: seen.last_checked_at,
                  latest_check: seen.latest_check,
              }
            : monitor;
    });
}

/**
 * The page's monitors, kept current by /dashboard/stream. Redis drops what is published while nobody
 * listens, so each time the stream (re)subscribes the page reloads `prop` from the database once.
 */
export function useLiveMonitors(loaded: Monitor[], prop: string): { monitors: Monitor[]; live: LiveState } {
    const [monitors, setMonitors] = useState(loaded);
    const [live, setLive] = useState<LiveState>('connecting');
    const [attempt, setAttempt] = useState(0);
    const retryTimer = useRef<ReturnType<typeof setTimeout>>(undefined);

    const stopped = useRef(false);

    useEffect(() => setMonitors((current) => merge(loaded, current)), [loaded]);
    useEffect(
        () => () => {
            stopped.current = true;
            clearTimeout(retryTimer.current);
        },
        [],
    );

    // The hook closes its EventSource on any error instead of letting the browser reconnect, so
    // reconnect here: a new URL opens a new connection. A session that ended answers 401, and then
    // no retry can help, so stop and send the user to log in.
    const retry = useCallback(() => {
        setLive('reconnecting');
        clearTimeout(retryTimer.current);
        void afterStreamDrop(STREAM_URL).then((next) => {
            if (stopped.current) {
                return;
            }
            if (next === 'signed-out') {
                setLive('signed-out');
                router.visit('/login');

                return;
            }
            retryTimer.current = setTimeout(() => setAttempt((count) => count + 1), RETRY_MS);
        });
    }, []);

    useEventStream(`${STREAM_URL}?attempt=${attempt}`, {
        eventName: ['subscribed', 'update'],
        // Keep only the latest message; the hook would otherwise collect every one for as long as the page is open.
        replace: true,
        onMessage: (event) => {
            if (event.type === 'subscribed') {
                setLive('live');
                router.reload({ only: [prop] });

                return;
            }
            const update = JSON.parse(event.data) as CheckCompleted;
            setMonitors((current) => current.map((monitor) => apply(monitor, update)));
        },
        onError: retry,
        onComplete: retry,
    });

    return { monitors, live };
}
