import { Link, router, usePage } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import MonitorStatusBadge from '../components/MonitorStatusBadge';
import { type LiveState, useLiveMonitors } from '../hooks/useLiveMonitors';
import AppLayout from '../layouts/AppLayout';
import type { DaySummary, Monitor } from '../types/monitor';

const liveLabels: Record<LiveState, [string, string]> = {
    connecting: ['Bağlanıyor…', 'bg-zinc-400'],
    live: ['Canlı', 'bg-emerald-500'],
    reconnecting: ['Bağlantı koptu, yeniden deneniyor…', 'bg-amber-500'],
    'signed-out': ['Oturum sona erdi, giriş sayfasına gidiliyor…', 'bg-red-500'],
};

function LiveIndicator({ live }: { live: LiveState }) {
    const [label, dot] = liveLabels[live];

    return (
        <span className="flex items-center gap-2 text-xs text-zinc-500" data-live={live}>
            <span className={`size-2 rounded-full ${dot}`} />
            {label}
        </span>
    );
}

function LatestResult({ monitor }: { monitor: Monitor }) {
    const check = monitor.latest_check;
    if (!check) {
        return <span className="text-xs text-zinc-500">Henüz kontrol edilmedi</span>;
    }

    return (
        <span className="flex flex-col items-end text-xs text-zinc-500 tabular-nums">
            <span>{check.response_ms === null ? 'yanıt yok' : `${check.response_ms} ms`}</span>
            <span title={check.checked_at}>{new Date(check.checked_at).toLocaleTimeString('tr-TR')}</span>
        </span>
    );
}

function DayStats({ summary }: { summary: DaySummary | undefined }) {
    if (!summary || summary.uptime.percent === null) {
        return <span className="text-xs text-zinc-500">Son 24 sa: veri yok</span>;
    }
    const percent = summary.uptime.percent.toLocaleString('tr-TR', { minimumFractionDigits: 2 });

    return (
        <span
            className="flex flex-col items-end text-xs text-zinc-500 tabular-nums"
            title={`Son 24 saat: ${summary.uptime.ok} / ${summary.uptime.checks} kontrol başarılı`}
        >
            <span className="font-medium text-zinc-800 dark:text-zinc-200">%{percent}</span>
            <span>{summary.avg_ms === null ? 'ort. —' : `ort. ${summary.avg_ms} ms`} · 24 sa</span>
        </span>
    );
}

interface Props {
    monitors: Monitor[];
    /** Keyed by monitor ID; loaded with the page, refreshed when a status changes. */
    summaries: Record<string, DaySummary>;
}

export default function Dashboard({ monitors: loaded, summaries }: Props) {
    const { auth } = usePage().props;
    const { monitors, live } = useLiveMonitors(loaded, 'monitors');

    // A status change moves the uptime most, so refresh the summaries then rather than on every check.
    const statuses = monitors.map((monitor) => `${monitor.id}:${monitor.status}`).join(',');
    const seenStatuses = useRef(statuses);
    useEffect(() => {
        if (seenStatuses.current !== statuses) {
            seenStatuses.current = statuses;
            router.reload({ only: ['summaries'] });
        }
    }, [statuses]);

    return (
        <AppLayout title="Dashboard">
            <div className="flex flex-col gap-4">
                <div className="flex flex-wrap items-center justify-between gap-4">
                    <div className="flex flex-col gap-1">
                        <h1 className="text-2xl font-semibold text-zinc-900 dark:text-zinc-100">
                            Merhaba, {auth.user?.name}
                        </h1>
                        <LiveIndicator live={live} />
                    </div>
                    <Link
                        href="/monitors/create"
                        className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                    >
                        Yeni monitör
                    </Link>
                </div>
                {monitors.length === 0 ? (
                    <div className="rounded-xl border border-dashed border-zinc-300 bg-white p-10 text-center text-sm text-zinc-500 dark:border-zinc-700 dark:bg-zinc-900">
                        Henüz monitör yok.
                    </div>
                ) : (
                    <ul className="divide-y divide-zinc-200 rounded-xl border border-zinc-200 bg-white dark:divide-zinc-800 dark:border-zinc-800 dark:bg-zinc-900">
                        {monitors.map((monitor) => (
                            <li key={monitor.id}>
                                <Link
                                    href={`/monitors/${monitor.id}`}
                                    className="flex items-center justify-between gap-4 px-5 py-4 hover:bg-zinc-50 dark:hover:bg-zinc-800/50"
                                >
                                    <div className="flex min-w-0 flex-col">
                                        <span className="font-medium text-zinc-900 dark:text-zinc-100">
                                            {monitor.name}
                                            {!monitor.is_active && (
                                                <span className="ml-2 text-xs text-zinc-500">(duraklatıldı)</span>
                                            )}
                                        </span>
                                        <span className="truncate text-sm text-zinc-500">{monitor.url}</span>
                                    </div>
                                    <div className="flex shrink-0 items-center gap-4">
                                        <DayStats summary={summaries[monitor.id]} />
                                        <LatestResult monitor={monitor} />
                                        <MonitorStatusBadge status={monitor.status} />
                                    </div>
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
            </div>
        </AppLayout>
    );
}
