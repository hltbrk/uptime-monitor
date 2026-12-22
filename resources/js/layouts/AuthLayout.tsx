import { Head } from '@inertiajs/react';
import type { ReactNode } from 'react';

interface Props {
    title: string;
    children: ReactNode;
}

export default function AuthLayout({ title, children }: Props) {
    return (
        <>
            <Head title={title} />
            <div className="flex min-h-screen items-center justify-center bg-zinc-50 p-6 dark:bg-zinc-950">
                <main className="flex w-full max-w-sm flex-col gap-6 rounded-xl border border-zinc-200 bg-white p-8 shadow-sm dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="flex flex-col gap-1">
                        <span className="text-xs font-semibold tracking-wide text-emerald-600 uppercase">
                            Uptime Monitor
                        </span>
                        <h1 className="text-xl font-semibold text-zinc-900 dark:text-zinc-100">{title}</h1>
                    </div>
                    {children}
                </main>
            </div>
        </>
    );
}
