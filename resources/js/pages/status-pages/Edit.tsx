import StatusPageForm from '../../components/StatusPageForm';
import AppLayout from '../../layouts/AppLayout';
import type { MonitorChoice, StatusPage } from '../../types/status-page';

interface Props {
    page: StatusPage;
    monitors: MonitorChoice[];
    monitor_ids: number[];
}

export default function Edit({ page, monitors, monitor_ids }: Props) {
    return (
        <AppLayout title={`${page.title} düzenle`}>
            <div className="flex max-w-2xl flex-col gap-6">
                <h1 className="text-2xl font-semibold text-zinc-900 dark:text-zinc-100">Durum sayfasını düzenle</h1>
                <StatusPageForm monitors={monitors} page={page} selectedIds={monitor_ids} submitLabel="Kaydet" />
            </div>
        </AppLayout>
    );
}
