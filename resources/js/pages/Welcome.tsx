import { Head, Link } from '@inertiajs/react';

interface Props {
    demoStatusUrl: string | null;
}

export default function Welcome({ demoStatusUrl }: Props) {
    return (
        <>
            <Head title="Uptime Monitor" />
            <div className="flex min-h-screen items-center justify-center bg-zinc-50 p-6 dark:bg-zinc-950">
                <main className="flex w-full max-w-lg flex-col gap-6 rounded-xl border border-zinc-200 bg-white p-8 shadow-sm dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="flex flex-col gap-3">
                        <span className="text-xs font-semibold tracking-wide text-emerald-600 uppercase">
                            Uptime Monitor
                        </span>
                        <h1 className="text-2xl font-semibold text-zinc-900 dark:text-zinc-100">
                            Siteniz düştüğünde ilk siz bilin.
                        </h1>
                        <p className="text-sm leading-6 text-zinc-600 dark:text-zinc-400">
                            Web sitelerinizi 30 saniyeden 10 dakikaya kadar aralıklarla kontrol eder, durumlarını canlı
                            bir panelde gösterir ve bir site düştüğünde ya da düzeldiğinde size haber verir.
                            Ziyaretçileriniz için herkese açık bir durum sayfası da hazırlayabilirsiniz.
                        </p>
                    </div>

                    <div className="flex flex-col gap-3 sm:flex-row">
                        <Link
                            href="/login"
                            className="rounded-md bg-zinc-900 px-4 py-2 text-center text-sm font-medium text-white hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                        >
                            Giriş yap
                        </Link>
                        <Link
                            href="/register"
                            className="rounded-md border border-zinc-300 px-4 py-2 text-center text-sm font-medium text-zinc-800 hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-200 dark:hover:bg-zinc-800"
                        >
                            Kayıt ol
                        </Link>
                    </div>

                    {demoStatusUrl && (
                        <p className="border-t border-zinc-200 pt-4 text-sm text-zinc-600 dark:border-zinc-800 dark:text-zinc-400">
                            Nasıl göründüğünü merak ediyor musunuz?{' '}
                            <Link
                                href={demoStatusUrl}
                                className="font-medium text-zinc-900 underline dark:text-zinc-100"
                            >
                                Örnek durum sayfasına bakın
                            </Link>
                        </p>
                    )}
                </main>
            </div>
        </>
    );
}
