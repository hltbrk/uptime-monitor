import { CartesianGrid, Legend, Line, LineChart, Tooltip, type TooltipContentProps, XAxis, YAxis } from 'recharts';

import type { ResponseBucket } from '../types/monitor';

const BUCKET_MS = 5 * 60 * 1000;
const Y_AXIS_WIDTH = 56;
const RIGHT_MARGIN = 12;

interface Point extends ResponseBucket {
    t: number;
}

const clock = (t: number) => new Date(t).toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' });
const range = (t: number) => `${clock(t)}–${clock(t + BUCKET_MS)}`;
const ms = (value: number | null) => (value === null ? '—' : `${value} ms`);

type Series = 'avg_ms' | 'max_ms';

/** A point with no neighbour on either side draws no segment, so mark it; others stay a plain line. */
function isolatedDot(points: Point[], series: Series, color: string) {
    return ({ index, cx, cy }: { index?: number; cx?: number; cy?: number }) => {
        const i = index ?? 0;
        const lonely =
            points[i]?.[series] !== null && points[i - 1]?.[series] == null && points[i + 1]?.[series] == null;

        return lonely && cx !== undefined && cy !== undefined ? (
            <circle key={i} cx={cx} cy={cy} r={4} fill={color} />
        ) : (
            <g key={i} />
        );
    };
}

type BucketState = 'none' | 'ok' | 'failed';

const state = (bucket: ResponseBucket): BucketState =>
    bucket.checks === 0 ? 'none' : bucket.failures > 0 ? 'failed' : 'ok';

const stateStyles: Record<BucketState, [string, string]> = {
    none: ['Veri yok', 'var(--status-none)'],
    ok: ['Hepsi başarılı', 'var(--status-good)'],
    failed: ['Başarısız kontrol var', 'var(--status-critical)'],
};

function BucketTooltip({ active, payload }: TooltipContentProps) {
    const point = payload?.[0]?.payload as Point | undefined;
    if (!active || !point) {
        return null;
    }

    return (
        <div className="rounded-md border border-zinc-200 bg-white px-3 py-2 text-xs shadow-sm dark:border-zinc-700 dark:bg-zinc-900">
            <p className="font-medium text-zinc-900 dark:text-zinc-100">{range(point.t)}</p>
            <dl className="mt-1 grid grid-cols-[auto_auto] gap-x-3 text-zinc-600 tabular-nums dark:text-zinc-300">
                <dt className="flex items-center gap-1.5">
                    <span className="h-0.5 w-3 rounded" style={{ background: 'var(--chart-avg)' }} />
                    Ortalama
                </dt>
                <dd className="text-right">{ms(point.avg_ms)}</dd>
                <dt className="flex items-center gap-1.5">
                    <span className="h-0.5 w-3 rounded" style={{ background: 'var(--chart-max)' }} />
                    En yüksek
                </dt>
                <dd className="text-right">{ms(point.max_ms)}</dd>
                <dt>Kontrol</dt>
                <dd className="text-right">{point.checks}</dd>
                <dt>Başarısız</dt>
                <dd className="text-right">{point.failures}</dd>
            </dl>
        </div>
    );
}

/** One cell per bucket under the chart: a bucket of only failures has no line point, so the strip says why. */
function FailureStrip({ points }: { points: Point[] }) {
    return (
        <div className="flex flex-col gap-2" style={{ paddingLeft: Y_AXIS_WIDTH, paddingRight: RIGHT_MARGIN }}>
            <div className="flex h-3 gap-px" aria-hidden>
                {points.map((point) => {
                    const [label, color] = stateStyles[state(point)];

                    return (
                        <span
                            key={point.t}
                            className="h-full flex-1 rounded-[1px]"
                            style={{ background: color }}
                            title={`${range(point.t)}: ${label} (${point.failures}/${point.checks})`}
                        />
                    );
                })}
            </div>
            <ul className="flex flex-wrap gap-4 text-xs text-zinc-500">
                {Object.values(stateStyles).map(([label, color]) => (
                    <li key={label} className="flex items-center gap-1.5">
                        <span className="size-2.5 rounded-sm" style={{ background: color }} />
                        {label}
                    </li>
                ))}
            </ul>
        </div>
    );
}

function BucketTable({ points }: { points: Point[] }) {
    const checked = points.filter((point) => point.checks > 0).reverse();

    return (
        <details className="text-sm">
            <summary className="cursor-pointer text-zinc-500 hover:text-zinc-800 dark:hover:text-zinc-200">
                Tablo olarak göster ({checked.length} dolu kova)
            </summary>
            <div className="mt-2 max-h-72 overflow-y-auto">
                <table className="w-full text-left text-xs tabular-nums">
                    <thead className="sticky top-0 bg-white text-zinc-500 dark:bg-zinc-900">
                        <tr>
                            <th className="py-1 font-medium">Aralık</th>
                            <th className="py-1 text-right font-medium">Ortalama</th>
                            <th className="py-1 text-right font-medium">En yüksek</th>
                            <th className="py-1 text-right font-medium">Kontrol</th>
                            <th className="py-1 text-right font-medium">Başarısız</th>
                        </tr>
                    </thead>
                    <tbody className="text-zinc-800 dark:text-zinc-200">
                        {checked.map((point) => (
                            <tr key={point.t} className="border-t border-zinc-100 dark:border-zinc-800">
                                <td className="py-1">{range(point.t)}</td>
                                <td className="py-1 text-right">{ms(point.avg_ms)}</td>
                                <td className="py-1 text-right">{ms(point.max_ms)}</td>
                                <td className="py-1 text-right">{point.checks}</td>
                                <td className="py-1 text-right">{point.failures}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
        </details>
    );
}

export default function ResponseChart({ buckets }: { buckets: ResponseBucket[] }) {
    const points: Point[] = buckets.map((bucket) => ({ ...bucket, t: Date.parse(bucket.starts_at) }));
    const ticks = points.filter(
        (point) => new Date(point.t).getMinutes() === 0 && new Date(point.t).getHours() % 3 === 0,
    );

    if (points.every((point) => point.checks === 0)) {
        return <p className="py-10 text-center text-sm text-zinc-500">Son 24 saatte kontrol yok.</p>;
    }

    return (
        <div className="flex flex-col gap-4">
            <LineChart
                responsive
                data={points}
                style={{ width: '100%', height: 260 }}
                margin={{ top: 8, right: RIGHT_MARGIN, bottom: 0, left: 0 }}
                accessibilityLayer
            >
                <CartesianGrid vertical={false} stroke="var(--chart-grid)" />
                <XAxis
                    dataKey="t"
                    type="number"
                    scale="time"
                    domain={['dataMin', 'dataMax']}
                    ticks={ticks.map((point) => point.t)}
                    tickFormatter={clock}
                    stroke="var(--chart-grid)"
                    tick={{ fill: 'var(--chart-text)', fontSize: 12 }}
                />
                <YAxis
                    width={Y_AXIS_WIDTH}
                    unit=" ms"
                    stroke="var(--chart-grid)"
                    tick={{ fill: 'var(--chart-text)', fontSize: 12 }}
                />
                <Tooltip content={BucketTooltip} />
                <Legend
                    verticalAlign="top"
                    align="right"
                    height={28}
                    iconType="plainline"
                    formatter={(value) => <span className="text-xs text-zinc-600 dark:text-zinc-300">{value}</span>}
                />
                <Line
                    name="Ortalama"
                    dataKey="avg_ms"
                    stroke="var(--chart-avg)"
                    strokeWidth={2}
                    dot={isolatedDot(points, 'avg_ms', 'var(--chart-avg)')}
                    isAnimationActive={false}
                />
                <Line
                    name="En yüksek"
                    dataKey="max_ms"
                    stroke="var(--chart-max)"
                    strokeWidth={2}
                    dot={isolatedDot(points, 'max_ms', 'var(--chart-max)')}
                    isAnimationActive={false}
                />
            </LineChart>
            <FailureStrip points={points} />
            <BucketTable points={points} />
        </div>
    );
}
