import type { DailyUptime } from '../types/status-page';

type DayState = 'good' | 'warning' | 'critical' | 'none';

// Colour is never alone: every bar has a title, the legend names each colour, and a table follows.
const stateStyles: Record<DayState, [string, string]> = {
    good: ['Kesintisiz (%100)', 'var(--status-good)'],
    warning: ['Kısa kesinti (%99 ve üstü)', 'var(--status-warning)'],
    critical: ['Kesinti (%99 altı)', 'var(--status-critical)'],
    none: ['Veri yok', 'var(--status-none)'],
};

function dayState(day: DailyUptime): DayState {
    if (day.percent === null) return 'none';
    if (day.percent === 100) return 'good';
    return day.percent >= 99 ? 'warning' : 'critical';
}

const dayLabel = (date: string) =>
    new Date(`${date}T00:00:00Z`).toLocaleDateString('tr-TR', { day: 'numeric', month: 'short', timeZone: 'UTC' });

export const percentLabel = (percent: number | null) =>
    percent === null ? 'Veri yok' : `%${percent.toLocaleString('tr-TR', { maximumFractionDigits: 2 })}`;

function dayTitle(day: DailyUptime) {
    return day.checks === 0
        ? `${dayLabel(day.date)} (UTC): veri yok`
        : `${dayLabel(day.date)} (UTC): ${percentLabel(day.percent)} (${day.ok}/${day.checks} kontrol başarılı)`;
}

/** One bar per UTC day, oldest on the left. */
export function UptimeBars({ name, days }: { name: string; days: DailyUptime[] }) {
    return (
        <div className="flex flex-col gap-1">
            <div className="flex h-8 gap-0.5" role="img" aria-label={`${name}: son ${days.length} günün çalışma oranı`}>
                {days.map((day) => (
                    <span
                        key={day.date}
                        className="h-full flex-1 rounded-sm hover:opacity-70"
                        style={{ background: stateStyles[dayState(day)][1] }}
                        title={dayTitle(day)}
                    />
                ))}
            </div>
            <div className="flex justify-between text-xs text-zinc-500">
                <span>{days.length} gün önce</span>
                <span>Bugün</span>
            </div>
        </div>
    );
}

export function UptimeLegend() {
    return (
        <ul className="flex flex-wrap gap-4 text-xs text-zinc-500">
            {Object.values(stateStyles).map(([label, color]) => (
                <li key={label} className="flex items-center gap-1.5">
                    <span className="size-2.5 rounded-sm" style={{ background: color }} />
                    {label}
                </li>
            ))}
        </ul>
    );
}

export function UptimeTable({ days }: { days: DailyUptime[] }) {
    const checked = days.filter((day) => day.checks > 0).reverse();

    return (
        <details className="text-sm">
            <summary className="cursor-pointer text-zinc-500 hover:text-zinc-800 dark:hover:text-zinc-200">
                Tablo olarak göster ({checked.length} gün veri var)
            </summary>
            <table className="mt-2 w-full text-left text-xs tabular-nums">
                <thead className="text-zinc-500">
                    <tr>
                        <th className="py-1 font-medium">Gün (UTC)</th>
                        <th className="py-1 text-right font-medium">Çalışma oranı</th>
                        <th className="py-1 text-right font-medium">Başarılı / kontrol</th>
                    </tr>
                </thead>
                <tbody className="text-zinc-800 dark:text-zinc-200">
                    {checked.map((day) => (
                        <tr key={day.date} className="border-t border-zinc-100 dark:border-zinc-800">
                            <td className="py-1">{dayLabel(day.date)}</td>
                            <td className="py-1 text-right">{percentLabel(day.percent)}</td>
                            <td className="py-1 text-right">
                                {day.ok} / {day.checks}
                            </td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </details>
    );
}

/** Uptime over all the days shown: total passing checks over total checks, rounded down like the server. */
export function overallPercent(days: DailyUptime[]): number | null {
    const checks = days.reduce((sum, day) => sum + day.checks, 0);
    const ok = days.reduce((sum, day) => sum + day.ok, 0);

    return checks === 0 ? null : Math.floor((ok * 10_000) / checks) / 100;
}
