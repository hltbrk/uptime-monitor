import { Link } from '@inertiajs/react';

import AppLayout from '../../layouts/AppLayout';
import type { StatusPageRow } from '../../types/status-page';

export default function Index({ pages }: { pages: StatusPageRow[] }) {
    return (
        <AppLayout title="Durum sayfaları">
            <div className="flex flex-col gap-4">
                <div className="flex flex-wrap items-center justify-between gap-4">
                    <h1 className="text-2xl font-semibold text-zinc-900 dark:text-zinc-100">Durum sayfaları</h1>
                    <Link
                        href="/status-pages/create"
                        className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                    >
                        Yeni durum sayfası
                    </Link>
                </div>
                {pages.length === 0 ? (
                    <div className="rounded-xl border border-dashed border-zinc-300 bg-white p-10 text-center text-sm text-zinc-500 dark:border-zinc-700 dark:bg-zinc-900">
                        Henüz durum sayfası yok.
                    </div>
                ) : (
                    <ul className="divide-y divide-zinc-200 rounded-xl border border-zinc-200 bg-white dark:divide-zinc-800 dark:border-zinc-800 dark:bg-zinc-900">
                        {pages.map((page) => (
                            <li key={page.id} className="flex flex-wrap items-center justify-between gap-4 px-5 py-4">
                                <div className="flex min-w-0 flex-col">
                                    <span className="font-medium text-zinc-900 dark:text-zinc-100">{page.title}</span>
                                    <span className="text-sm text-zinc-500">
                                        {page.monitors} monitör ·{' '}
                                        {page.is_public ? (
                                            <a href={`/status/${page.slug}`} className="hover:underline">
                                                /status/{page.slug}
                                            </a>
                                        ) : (
                                            <>/status/{page.slug} (yayında değil)</>
                                        )}
                                    </span>
                                </div>
                                <div className="flex items-center gap-3 text-sm">
                                    <Link
                                        href={`/status-pages/${page.id}/edit`}
                                        className="text-zinc-700 hover:underline dark:text-zinc-300"
                                    >
                                        Düzenle
                                    </Link>
                                    <Link
                                        href={`/status-pages/${page.id}`}
                                        method="delete"
                                        as="button"
                                        onBefore={() => confirm(`"${page.title}" silinsin mi?`)}
                                        className="text-red-700 hover:underline dark:text-red-400"
                                    >
                                        Sil
                                    </Link>
                                </div>
                            </li>
                        ))}
                    </ul>
                )}
            </div>
        </AppLayout>
    );
}
