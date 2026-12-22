import MonitorForm from '../../components/MonitorForm';
import AppLayout from '../../layouts/AppLayout';
import type { Monitor, MonitorFormOptions } from '../../types/monitor';

export default function Edit({ monitor, options }: { monitor: Monitor; options: MonitorFormOptions }) {
    return (
        <AppLayout title={`${monitor.name} düzenle`}>
            <div className="flex max-w-2xl flex-col gap-6">
                <h1 className="text-2xl font-semibold text-zinc-900 dark:text-zinc-100">Monitörü düzenle</h1>
                <MonitorForm options={options} monitor={monitor} submitLabel="Kaydet" />
            </div>
        </AppLayout>
    );
}
