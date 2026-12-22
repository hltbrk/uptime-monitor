import { Form, Link } from '@inertiajs/react';

import TextField from '../../components/TextField';
import AuthLayout from '../../layouts/AuthLayout';

export default function Login() {
    return (
        <AuthLayout title="Giriş yap">
            <Form action="/login" method="post" resetOnError={['password']} className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <TextField
                            label="E-posta"
                            name="email"
                            type="email"
                            autoComplete="email"
                            required
                            autoFocus
                            error={errors.email}
                        />
                        <TextField
                            label="Şifre"
                            name="password"
                            type="password"
                            autoComplete="current-password"
                            required
                            error={errors.password}
                        />
                        <label className="flex items-center gap-2 text-sm text-zinc-700 dark:text-zinc-300">
                            <input type="checkbox" name="remember" className="rounded border-zinc-300" />
                            Beni hatırla
                        </label>
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                        >
                            Giriş yap
                        </button>
                    </>
                )}
            </Form>
            <p className="text-sm text-zinc-600 dark:text-zinc-400">
                Hesabın yok mu?{' '}
                <Link href="/register" className="font-medium text-zinc-900 underline dark:text-zinc-100">
                    Kayıt ol
                </Link>
            </p>
        </AuthLayout>
    );
}
