import '@inertiajs/core';

export interface AuthUser {
    id: number;
    name: string;
    email: string;
}

// Mirrors `HandleInertiaRequests::share` in src/http/middleware/handle_inertia_requests.rs.
declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            name: string;
            status: string | null;
            auth: { user: AuthUser | null };
        };
    }
}
