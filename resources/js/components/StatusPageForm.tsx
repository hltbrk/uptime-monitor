import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

import type { MonitorChoice, StatusPage } from '../types/status-page';
import TextField from './TextField';

interface Props {
    monitors: MonitorChoice[];
    page?: StatusPage;
    selectedIds?: number[];
    submitLabel: string;
}

const smallButton =
    'rounded border border-zinc-300 px-2 py-0.5 text-xs text-zinc-700 hover:bg-zinc-100 disabled:opacity-30 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800';

export default function StatusPageForm({ monitors, page, selectedIds = [], submitLabel }: Props) {
    const [selected, setSelected] = useState<number[]>(selectedIds);
    const byId = new Map(monitors.map((monitor) => [monitor.id, monitor]));
    const available = monitors.filter((monitor) => !selected.includes(monitor.id));

    const move = (index: number, by: number) =>
        setSelected((ids) => {
            const next = [...ids];
            [next[index], next[index + by]] = [next[index + by], next[index]];
            return next;
        });

    return (
        <Form
            action={page ? `/status-pages/${page.id}` : '/status-pages'}
            method={page ? 'put' : 'post'}
            className="flex flex-col gap-5"
        >
            {({ errors, processing }) => (
                <>
                    <TextField label="Başlık" name="title" defaultValue={page?.title} required error={errors.title} />
                    <div className="flex flex-col gap-1">
                        <TextField
                            label="Adres"
                            name="slug"
                            defaultValue={page?.slug}
                            placeholder={page ? undefined : 'Boş bırakılırsa başlıktan üretilir'}
                            required={Boolean(page)}
                            error={errors.slug}
                        />
                        <span className="text-xs text-zinc-500">
                            Herkese açık adres: /status/{'{adres}'} — küçük harf, rakam ve tire.
                        </span>
                    </div>
                    <label className="flex items-center gap-2 text-sm text-zinc-800 dark:text-zinc-200">
                        <input type="checkbox" name="is_public" defaultChecked={page?.is_public ?? false} />
                        Herkese açık (giriş yapmadan görülebilir)
                    </label>

                    <fieldset className="flex flex-col gap-2">
                        <legend className="mb-2 text-sm font-medium text-zinc-800 dark:text-zinc-200">
                            Sayfadaki monitörler (sırayla)
                        </legend>
                        {selected.map((id) => (
                            <input key={id} type="hidden" name="monitor_ids[]" value={id} />
                        ))}
                        {selected.length === 0 ? (
                            <p className="text-sm text-zinc-500">Henüz monitör seçilmedi.</p>
                        ) : (
                            <ol className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 dark:divide-zinc-800 dark:border-zinc-800">
                                {selected.map((id, index) => (
                                    <li key={id} className="flex items-center justify-between gap-3 px-3 py-2 text-sm">
                                        <span className="text-zinc-900 dark:text-zinc-100">
                                            {index + 1}. {byId.get(id)?.name ?? `#${id}`}
                                        </span>
                                        <span className="flex gap-1">
                                            <button
                                                type="button"
                                                className={smallButton}
                                                disabled={index === 0}
                                                onClick={() => move(index, -1)}
                                                aria-label="Yukarı taşı"
                                            >
                                                ↑
                                            </button>
                                            <button
                                                type="button"
                                                className={smallButton}
                                                disabled={index === selected.length - 1}
                                                onClick={() => move(index, 1)}
                                                aria-label="Aşağı taşı"
                                            >
                                                ↓
                                            </button>
                                            <button
                                                type="button"
                                                className={smallButton}
                                                onClick={() =>
                                                    setSelected((ids) => ids.filter((other) => other !== id))
                                                }
                                            >
                                                Çıkar
                                            </button>
                                        </span>
                                    </li>
                                ))}
                            </ol>
                        )}
                        {errors.monitor_ids && (
                            <span className="text-sm text-red-600 dark:text-red-400">{errors.monitor_ids}</span>
                        )}
                        {available.length > 0 && (
                            <ul className="flex flex-wrap gap-2">
                                {available.map((monitor) => (
                                    <li key={monitor.id}>
                                        <button
                                            type="button"
                                            className={smallButton}
                                            title={monitor.url}
                                            onClick={() => setSelected((ids) => [...ids, monitor.id])}
                                        >
                                            + {monitor.name}
                                        </button>
                                    </li>
                                ))}
                            </ul>
                        )}
                        <span className="text-xs text-zinc-500">
                            Ziyaretçiler yalnızca monitörün adını ve durumunu görür; URL ve hata mesajları gösterilmez.
                        </span>
                    </fieldset>

                    <div className="flex items-center gap-3">
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                        >
                            {submitLabel}
                        </button>
                        <Link href="/status-pages" className="text-sm text-zinc-600 hover:underline dark:text-zinc-400">
                            Vazgeç
                        </Link>
                    </div>
                </>
            )}
        </Form>
    );
}
