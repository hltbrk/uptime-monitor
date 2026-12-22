import type { Uptime } from './monitor';

// Mirrors `PublicStatusPage` in src/models/status_page.rs: all a visitor is sent.
export type PublicState = 'pending' | 'up' | 'down' | 'paused';

export interface DailyUptime extends Uptime {
    /** A UTC day, `YYYY-MM-DD`. */
    date: string;
}

export interface PublicMonitor {
    name: string;
    state: PublicState;
    outage_since: string | null;
    days: DailyUptime[];
}

export interface PublicStatusPage {
    title: string;
    monitors: PublicMonitor[];
    generated_at: string;
}

// Mirrors `StatusPage` (src/models/status_page.rs) as the edit page receives it.
export interface StatusPage {
    id: number;
    slug: string;
    title: string;
    is_public: boolean;
}

// Mirrors `StatusPageRow` and `MonitorChoice` in src/http/handlers/status_pages.rs.
export interface StatusPageRow extends StatusPage {
    monitors: number;
}

export interface MonitorChoice {
    id: number;
    name: string;
    url: string;
}
