import StatusPageForm from '../../components/StatusPageForm';
import AppLayout from '../../layouts/AppLayout';
import type { MonitorChoice } from '../../types/status-page';

export default function Create({ monitors }: { monitors: MonitorChoice[] }) {
    return (
        <AppLayout title="Yeni durum sayfası">
            <div className="flex max-w-2xl flex-col gap-6">
                <h1 className="text-2xl font-semibold text-zinc-900 dark:text-zinc-100">Yeni durum sayfası</h1>
                <StatusPageForm monitors={monitors} submitLabel="Oluştur" />
            </div>
        </AppLayout>
    );
}
