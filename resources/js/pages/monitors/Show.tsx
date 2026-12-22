import { Link, router } from '@inertiajs/react';
import { useEffect, useMemo, useRef } from 'react';

import MonitorStatusBadge from '../../components/MonitorStatusBadge';
import ResponseChart from '../../components/ResponseChart';
import { useLiveMonitors } from '../../hooks/useLiveMonitors';
import AppLayout from '../../layouts/AppLayout';
import type {
    IncidentResolution,
    IncidentRow,
    Monitor,
    Paginated,
    ResponseBucket,
    Uptime,
    UptimeSummary,
} from '../../types/monitor';

interface Props {
    monitor: Monitor;
    chart: ResponseBucket[];
    uptime: UptimeSummary;
    incidents: Paginated<IncidentRow>;
}

const resolutionLabels: Record<IncidentResolution, string> = {
    recovered: 'Düzeldi',
    settings_changed: 'Ayar değişti',
    paused: 'Duraklatıldı',
};

const dateTime = (value: string) =>
    new Date(value).toLocaleString('tr-TR', { dateStyle: 'medium', timeStyle: 'short' });

function duration(seconds: number): string {
    const days = Math.floor(seconds / 86_400);
    const hours = Math.floor((seconds % 86_400) / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const parts = [days && `${days} g`, hours && `${hours} sa`, minutes && `${minutes} dk`].filter(Boolean);

    return parts.length > 0 ? parts.join(' ') : `${seconds} sn`;
}

function UptimeTile({ label, uptime }: { label: string; uptime: Uptime }) {
    return (
        <div className="flex flex-col gap-1 rounded-xl border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
            <span className="text-sm text-zinc-500">{label}</span>
            <span className="text-3xl font-semibold text-zinc-900 tabular-nums dark:text-zinc-100">
                {uptime.percent === null
                    ? 'Veri yok'
                    : `%${uptime.percent.toLocaleString('tr-TR', { minimumFractionDigits: 2 })}`}
            </span>
            <span className="text-xs text-zinc-500 tabular-nums">
                {uptime.checks === 0 ? 'Bu aralıkta kontrol yok' : `${uptime.ok} / ${uptime.checks} kontrol başarılı`}
            </span>
        </div>
    );
}

function IncidentList({ incidents }: { incidents: Paginated<IncidentRow> }) {
    if (incidents.total === 0) {
        return <p className="p-6 text-center text-sm text-zinc-500">Kesinti kaydı yok.</p>;
    }
    const pageLink = (url: string | null, label: string) =>
        url ? (
            <Link
                href={url}
                only={['incidents']}
                preserveScroll
                preserveState
                className="rounded-md border border-zinc-300 px-3 py-1 hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
            >
                {label}
            </Link>
        ) : (
            <span className="rounded-md border border-zinc-200 px-3 py-1 text-zinc-400 dark:border-zinc-800">
                {label}
            </span>
        );

    return (
        <div className="flex flex-col">
            <ul className="divide-y divide-zinc-200 dark:divide-zinc-800">
                {incidents.data.map((incident) => (
                    <li
                        key={incident.id}
                        className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1 px-5 py-3"
                    >
                        <div className="flex min-w-0 flex-col">
                            <span className="text-sm text-zinc-900 dark:text-zinc-100">
                                {dateTime(incident.started_at)}
                                {incident.resolved_at && ` → ${dateTime(incident.resolved_at)}`}
                            </span>
                            <span className="truncate text-xs text-zinc-500" title={incident.cause}>
                                {incident.cause}
                            </span>
                        </div>
                        <div className="flex items-center gap-3 text-sm tabular-nums">
                            <span className="text-zinc-700 dark:text-zinc-300">
                                {duration(incident.duration_seconds)}
                            </span>
                            {incident.resolution ? (
                                <span className="rounded-full bg-zinc-100 px-2.5 py-0.5 text-xs text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300">
                                    {resolutionLabels[incident.resolution]}
                                </span>
                            ) : (
                                <span className="rounded-full bg-red-100 px-2.5 py-0.5 text-xs font-medium text-red-800 dark:bg-red-950 dark:text-red-300">
                                    Devam ediyor
                                </span>
                            )}
                        </div>
                    </li>
                ))}
            </ul>
            {incidents.last_page > 1 && (
                <nav className="flex items-center justify-between border-t border-zinc-200 px-5 py-3 text-sm dark:border-zinc-800">
                    {pageLink(incidents.prev_page_url, 'Önceki')}
                    <span className="text-zinc-500 tabular-nums">
                        Sayfa {incidents.current_page} / {incidents.last_page}
                    </span>
                    {pageLink(incidents.next_page_url, 'Sonraki')}
                </nav>
            )}
        </div>
    );
}

export default function Show({ monitor: loaded, chart, uptime, incidents }: Props) {
    const list = useMemo(() => [loaded], [loaded]);
    const { monitors, live } = useLiveMonitors(list, 'monitor');
    const monitor = monitors[0] ?? loaded;
    const check = monitor.latest_check;

    // A status change opens or closes an incident, so refresh the list and the uptime with it.
    const status = useRef(monitor.status);
    useEffect(() => {
        if (status.current !== monitor.status) {
            status.current = monitor.status;
            router.reload({ only: ['incidents', 'uptime'] });
        }
    }, [monitor.status]);

    const details: [string, string][] = [
        ['URL', monitor.url],
        ['Yöntem', monitor.method],
        ['Kontrol aralığı', `${monitor.interval_seconds} sn`],
        ['Zaman aşımı', `${monitor.timeout_ms} ms`],
        ['Beklenen durum kodu', String(monitor.expected_status)],
        ['Etkin', monitor.is_active ? 'Evet' : 'Hayır (duraklatıldı)'],
        [
            'Son kontrol',
            check
                ? `${new Date(check.checked_at).toLocaleString('tr-TR')} · ${
                      check.response_ms === null ? 'yanıt yok' : `${check.response_ms} ms`
                  }${check.status_code === null ? '' : ` · HTTP ${check.status_code}`}`
                : 'Henüz yok',
        ],
    ];

    return (
        <AppLayout title={monitor.name}>
            <div className="flex flex-col gap-6">
                <div className="flex flex-wrap items-center justify-between gap-4">
                    <div className="flex items-center gap-3">
                        <h1 className="text-2xl font-semibold text-zinc-900 dark:text-zinc-100">{monitor.name}</h1>
                        <MonitorStatusBadge status={monitor.status} />
                        <span className="text-xs text-zinc-500" data-live={live}>
                            {live === 'live' ? 'Canlı' : live === 'reconnecting' ? 'Yeniden bağlanıyor…' : ''}
                        </span>
                    </div>
                    <div className="flex items-center gap-2">
                        <Link
                            href={`/monitors/${monitor.id}/edit`}
                            className="rounded-md border border-zinc-300 px-3 py-1.5 text-sm font-medium text-zinc-800 hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-200 dark:hover:bg-zinc-800"
                        >
                            Düzenle
                        </Link>
                        <Link
                            href={`/monitors/${monitor.id}`}
                            method="delete"
                            as="button"
                            onBefore={() => confirm(`"${monitor.name}" ve tüm geçmişi silinsin mi?`)}
                            className="rounded-md border border-red-300 px-3 py-1.5 text-sm font-medium text-red-700 hover:bg-red-50 dark:border-red-900 dark:text-red-400 dark:hover:bg-red-950"
                        >
                            Sil
                        </Link>
                    </div>
                </div>

                <div className="grid gap-4 sm:grid-cols-2">
                    <UptimeTile label="Uptime · son 24 saat" uptime={uptime.day} />
                    <UptimeTile label="Uptime · son 7 gün" uptime={uptime.week} />
                </div>

                <section className="flex flex-col gap-3 rounded-xl border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="flex flex-col">
                        <h2 className="font-medium text-zinc-900 dark:text-zinc-100">Yanıt süresi · son 24 saat</h2>
                        <p className="text-xs text-zinc-500">
                            5 dakikalık kovalar; süreler yalnızca başarılı kontrollerden. Sayfa açılışındaki veridir.
                        </p>
                    </div>
                    <ResponseChart buckets={chart} />
                </section>

                <section className="rounded-xl border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="border-b border-zinc-200 px-5 py-3 font-medium text-zinc-900 dark:border-zinc-800 dark:text-zinc-100">
                        Kesintiler <span className="text-sm font-normal text-zinc-500">({incidents.total})</span>
                    </h2>
                    <IncidentList incidents={incidents} />
                </section>

                <dl className="grid gap-x-6 gap-y-3 rounded-xl border border-zinc-200 bg-white p-6 text-sm sm:grid-cols-[max-content_1fr] dark:border-zinc-800 dark:bg-zinc-900">
                    {details.map(([term, value]) => (
                        <div key={term} className="contents">
                            <dt className="text-zinc-500">{term}</dt>
                            <dd className="break-all text-zinc-900 dark:text-zinc-100">{value}</dd>
                        </div>
                    ))}
                </dl>
            </div>
        </AppLayout>
    );
}
