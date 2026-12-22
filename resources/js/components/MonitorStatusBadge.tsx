import type { MonitorStatus } from '../types/monitor';

const styles: Record<MonitorStatus, string> = {
    up: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300',
    down: 'bg-red-100 text-red-800 dark:bg-red-950 dark:text-red-300',
    pending: 'bg-zinc-100 text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300',
};

const labels: Record<MonitorStatus, string> = {
    up: 'Çalışıyor',
    down: 'Erişilemiyor',
    pending: 'Bekliyor',
};

export default function MonitorStatusBadge({ status }: { status: MonitorStatus }) {
    return <span className={`rounded-full px-2.5 py-0.5 text-xs font-medium ${styles[status]}`}>{labels[status]}</span>;
}
