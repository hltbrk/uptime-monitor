// Mirrors `Monitor` in src/models/monitor.rs as it serializes to Inertia props.
export type HttpMethod = 'GET' | 'HEAD';
export type MonitorStatus = 'pending' | 'up' | 'down';

export interface Monitor {
    id: number;
    user_id: number;
    name: string;
    url: string;
    method: HttpMethod;
    interval_seconds: number;
    timeout_ms: number;
    expected_status: number;
    is_active: boolean;
    status: MonitorStatus;
    last_checked_at: string | null;
    next_check_at: string;
    created_at: string;
    updated_at: string;
    /** Present when the page loaded the `latest_check` relationship; `null` before the first check. */
    latest_check?: LatestCheck | null;
}

// The parts of `Check` (src/models/check.rs) that pages show for a monitor's latest result.
export interface LatestCheck {
    ok: boolean;
    status_code: number | null;
    response_ms: number | null;
    checked_at: string;
}

// Mirrors `CheckCompleted` in src/events/mod.rs, as /dashboard/stream sends it.
export interface CheckCompleted extends LatestCheck {
    monitor_id: number;
    status: MonitorStatus;
}

// Mirrors `form_options` in src/http/handlers/monitors.rs.
export interface MonitorFormOptions {
    intervals: number[];
    methods: HttpMethod[];
    max_timeout_ms: number;
    timeout_margin_ms: number;
}

// Mirrors `ResponseBucket` in src/models/check.rs: one 5 minute slice of the detail page's chart.
export interface ResponseBucket {
    starts_at: string;
    checks: number;
    failures: number;
    avg_ms: number | null;
    max_ms: number | null;
}

// Mirrors `Uptime` / `UptimeSummary` in src/models/check.rs; `percent` is null without checks.
export interface Uptime {
    checks: number;
    ok: number;
    percent: number | null;
}

// Mirrors `DaySummary` in src/models/check.rs: the dashboard's last 24 hours of one monitor.
export interface DaySummary {
    uptime: Uptime;
    avg_ms: number | null;
}

export interface UptimeSummary {
    day: Uptime;
    week: Uptime;
}

export type IncidentResolution = 'recovered' | 'settings_changed' | 'paused';

// Mirrors `IncidentRow` in src/http/handlers/monitors.rs.
export interface IncidentRow {
    id: number;
    started_at: string;
    resolved_at: string | null;
    resolution: IncidentResolution | null;
    cause: string;
    duration_seconds: number;
}

// The parts of the framework's `Paginator` JSON the pages read.
export interface Paginated<T> {
    data: T[];
    current_page: number;
    last_page: number;
    total: number;
    prev_page_url: string | null;
    next_page_url: string | null;
}
