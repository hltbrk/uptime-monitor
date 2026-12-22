import { Head } from '@inertiajs/react';

import { overallPercent, percentLabel, UptimeBars, UptimeLegend, UptimeTable } from '../../components/UptimeBars';
import type { PublicMonitor, PublicState, PublicStatusPage } from '../../types/status-page';

const stateStyles: Record<PublicState, [string, string]> = {
    up: ['Çalışıyor', 'bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300'],
    down: ['Kesinti var', 'bg-red-100 text-red-800 dark:bg-red-950 dark:text-red-300'],
    pending: ['Henüz ölçülmedi', 'bg-zinc-100 text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300'],
    paused: ['İzleme durduruldu', 'bg-zinc-100 text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300'],
};

const dateTime = (value: string) =>
    new Date(value).toLocaleString('tr-TR', { dateStyle: 'medium', timeStyle: 'short' });

function Summary({ monitors }: { monitors: PublicMonitor[] }) {
    const down = monitors.filter((monitor) => monitor.state === 'down').length;
    const [text, style] =
        down === 0
            ? [
                  'Tüm sistemler çalışıyor',
                  'border-emerald-200 bg-emerald-50 text-emerald-900 dark:border-emerald-900 dark:bg-emerald-950 dark:text-emerald-200',
              ]
            : [
                  `${down} sistemde kesinti var`,
                  'border-red-200 bg-red-50 text-red-900 dark:border-red-900 dark:bg-red-950 dark:text-red-200',
              ];

    return <div className={`rounded-xl border px-5 py-4 font-medium ${style}`}>{text}</div>;
}

function MonitorRow({ monitor }: { monitor: PublicMonitor }) {
    const [label, badge] = stateStyles[monitor.state];

    return (
        <li className="flex flex-col gap-3 px-5 py-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="font-medium text-zinc-900 dark:text-zinc-100">{monitor.name}</span>
                <div className="flex items-center gap-3 text-sm">
                    <span className="text-zinc-500 tabular-nums">
                        {percentLabel(overallPercent(monitor.days))} · {monitor.days.length} gün
                    </span>
                    <span className={`rounded-full px-2.5 py-0.5 text-xs font-medium ${badge}`}>{label}</span>
                </div>
            </div>
            {monitor.outage_since && (
                <span className="text-sm text-red-700 dark:text-red-400">
                    Kesinti {dateTime(monitor.outage_since)} itibarıyla sürüyor.
                </span>
            )}
            <UptimeBars name={monitor.name} days={monitor.days} />
            <UptimeTable days={monitor.days} />
        </li>
    );
}

export default function Show({ page }: { page: PublicStatusPage }) {
    return (
        <>
            <Head title={page.title} />
            <div className="min-h-screen bg-zinc-50 dark:bg-zinc-950">
                <main className="mx-auto flex max-w-3xl flex-col gap-6 px-6 py-12">
                    <h1 className="text-3xl font-semibold text-zinc-900 dark:text-zinc-100">{page.title}</h1>
                    <Summary monitors={page.monitors} />
                    {page.monitors.length === 0 ? (
                        <p className="text-sm text-zinc-500">Bu sayfada henüz izlenen sistem yok.</p>
                    ) : (
                        <ul className="divide-y divide-zinc-200 rounded-xl border border-zinc-200 bg-white dark:divide-zinc-800 dark:border-zinc-800 dark:bg-zinc-900">
                            {page.monitors.map((monitor, index) => (
                                // Names may repeat and the page carries no IDs, so position is the key.
                                <MonitorRow key={index} monitor={monitor} />
                            ))}
                        </ul>
                    )}
                    <div className="flex flex-col gap-2">
                        <UptimeLegend />
                        <p className="text-xs text-zinc-500">
                            Çubuklar UTC günleridir; oran o gün başarılı kontrollerin tüm kontrollere oranı. Son
                            güncelleme: {dateTime(page.generated_at)} (en fazla 30 sn gecikmeli).
                        </p>
                    </div>
                </main>
            </div>
        </>
    );
}
