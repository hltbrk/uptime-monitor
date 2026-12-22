import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

import type { Monitor, MonitorFormOptions } from '../types/monitor';
import TextField from './TextField';

interface Props {
    options: MonitorFormOptions;
    monitor?: Monitor;
    submitLabel: string;
}

const selectClass =
    'rounded-md border border-zinc-300 bg-white px-3 py-2 text-zinc-900 outline-none focus:border-zinc-500 focus:ring-2 focus:ring-zinc-200 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:focus:ring-zinc-800';

function intervalLabel(seconds: number) {
    return seconds < 60 ? `${seconds} saniye` : `${seconds / 60} dakika`;
}

export default function MonitorForm({ options, monitor, submitLabel }: Props) {
    const action = monitor ? `/monitors/${monitor.id}` : '/monitors';
    const [interval, setIntervalSeconds] = useState(monitor?.interval_seconds ?? 60);
    // Same formula as Monitor::max_timeout_ms; the server and the database check it too.
    const maxTimeout = Math.min(options.max_timeout_ms, interval * 1000 - options.timeout_margin_ms);

    return (
        <Form action={action} method={monitor ? 'put' : 'post'} className="flex flex-col gap-4">
            {({ errors, processing }) => (
                <>
                    <TextField label="Ad" name="name" defaultValue={monitor?.name} required error={errors.name} />
                    <TextField
                        label="URL"
                        name="url"
                        type="url"
                        placeholder="https://example.com/health"
                        defaultValue={monitor?.url}
                        required
                        error={errors.url}
                    />
                    <div className="grid gap-4 sm:grid-cols-2">
                        <label className="flex flex-col gap-1.5 text-sm">
                            <span className="font-medium text-zinc-800 dark:text-zinc-200">Yöntem</span>
                            <select name="method" defaultValue={monitor?.method ?? 'GET'} className={selectClass}>
                                {options.methods.map((method) => (
                                    <option key={method} value={method}>
                                        {method}
                                    </option>
                                ))}
                            </select>
                            {errors.method && <span className="text-red-600 dark:text-red-400">{errors.method}</span>}
                        </label>
                        <label className="flex flex-col gap-1.5 text-sm">
                            <span className="font-medium text-zinc-800 dark:text-zinc-200">Kontrol aralığı</span>
                            <select
                                name="interval_seconds"
                                value={interval}
                                onChange={(event) => setIntervalSeconds(Number(event.target.value))}
                                className={selectClass}
                            >
                                {options.intervals.map((seconds) => (
                                    <option key={seconds} value={seconds}>
                                        {intervalLabel(seconds)}
                                    </option>
                                ))}
                            </select>
                            {errors.interval_seconds && (
                                <span className="text-red-600 dark:text-red-400">{errors.interval_seconds}</span>
                            )}
                        </label>
                        <div className="flex flex-col gap-1">
                            <TextField
                                label="Zaman aşımı (ms)"
                                name="timeout_ms"
                                type="number"
                                min={100}
                                max={maxTimeout}
                                defaultValue={monitor?.timeout_ms ?? 5000}
                                required
                                error={errors.timeout_ms}
                            />
                            <span className="text-xs text-zinc-500 dark:text-zinc-400">
                                Bu aralıkta en fazla {maxTimeout} ms: kontrol, bir sonrakinden önce bitmeli.
                            </span>
                        </div>
                        <TextField
                            label="Beklenen HTTP durum kodu"
                            name="expected_status"
                            type="number"
                            min={100}
                            max={599}
                            defaultValue={monitor?.expected_status ?? 200}
                            required
                            error={errors.expected_status}
                        />
                    </div>
                    <label className="flex items-center gap-2 text-sm text-zinc-800 dark:text-zinc-200">
                        <input type="checkbox" name="is_active" defaultChecked={monitor?.is_active ?? true} />
                        Etkin (kontroller çalışsın)
                    </label>
                    <div className="flex items-center gap-3">
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                        >
                            {submitLabel}
                        </button>
                        <Link
                            href={monitor ? `/monitors/${monitor.id}` : '/dashboard'}
                            className="text-sm text-zinc-600 hover:underline dark:text-zinc-400"
                        >
                            Vazgeç
                        </Link>
                    </div>
                </>
            )}
        </Form>
    );
}
