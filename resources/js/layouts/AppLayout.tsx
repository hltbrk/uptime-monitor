import { Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

interface Props {
    title: string;
    children: ReactNode;
}

export default function AppLayout({ title, children }: Props) {
    const { auth } = usePage().props;

    return (
        <>
            <Head title={title} />
            <div className="min-h-screen bg-zinc-50 dark:bg-zinc-950">
                <header className="border-b border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="mx-auto flex max-w-5xl items-center justify-between gap-4 px-6 py-4">
                        <Link href="/dashboard" className="font-semibold text-zinc-900 dark:text-zinc-100">
                            Uptime Monitor
                        </Link>
                        {auth.user && (
                            <div className="flex items-center gap-4 text-sm text-zinc-600 dark:text-zinc-400">
                                <Link href="/status-pages" className="hover:text-zinc-900 dark:hover:text-zinc-100">
                                    Durum sayfaları
                                </Link>
                                <span>{auth.user.name}</span>
                                <Link
                                    href="/logout"
                                    method="post"
                                    as="button"
                                    className="rounded-md border border-zinc-300 px-3 py-1.5 font-medium text-zinc-800 hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-200 dark:hover:bg-zinc-800"
                                >
                                    Çıkış yap
                                </Link>
                            </div>
                        )}
                    </div>
                </header>
                <main className="mx-auto max-w-5xl px-6 py-8">{children}</main>
            </div>
        </>
    );
}
