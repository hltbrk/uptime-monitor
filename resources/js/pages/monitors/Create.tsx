import MonitorForm from '../../components/MonitorForm';
import AppLayout from '../../layouts/AppLayout';
import type { MonitorFormOptions } from '../../types/monitor';

export default function Create({ options }: { options: MonitorFormOptions }) {
    return (
        <AppLayout title="Yeni monitör">
            <div className="flex max-w-2xl flex-col gap-6">
                <h1 className="text-2xl font-semibold text-zinc-900 dark:text-zinc-100">Yeni monitör</h1>
                <MonitorForm options={options} submitLabel="Monitörü oluştur" />
            </div>
        </AppLayout>
    );
}
