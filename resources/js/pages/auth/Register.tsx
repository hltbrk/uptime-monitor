import { Form, Link } from '@inertiajs/react';

import TextField from '../../components/TextField';
import AuthLayout from '../../layouts/AuthLayout';

export default function Register() {
    return (
        <AuthLayout title="Kayıt ol">
            <Form
                action="/register"
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="flex flex-col gap-4"
            >
                {({ errors, processing }) => (
                    <>
                        <TextField label="Ad" name="name" autoComplete="name" required autoFocus error={errors.name} />
                        <TextField
                            label="E-posta"
                            name="email"
                            type="email"
                            autoComplete="email"
                            required
                            error={errors.email}
                        />
                        <TextField
                            label="Şifre"
                            name="password"
                            type="password"
                            autoComplete="new-password"
                            required
                            error={errors.password}
                        />
                        <TextField
                            label="Şifre (tekrar)"
                            name="password_confirmation"
                            type="password"
                            autoComplete="new-password"
                            required
                        />
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
                        >
                            Hesap oluştur
                        </button>
                    </>
                )}
            </Form>
            <p className="text-sm text-zinc-600 dark:text-zinc-400">
                Zaten hesabın var mı?{' '}
                <Link href="/login" className="font-medium text-zinc-900 underline dark:text-zinc-100">
                    Giriş yap
                </Link>
            </p>
        </AuthLayout>
    );
}
