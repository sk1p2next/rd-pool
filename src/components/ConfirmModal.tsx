import { useState, type ReactNode } from 'react';
import { AlertCircle, Loader2 } from 'lucide-react';
import { errText } from '../api';
import { cx } from '../utils';
import { Modal } from './Modal';

export interface ConfirmRequest {
  title: string;
  body: ReactNode;
  confirmLabel: string;
  tone: 'danger' | 'warning' | 'primary';
  onConfirm: () => Promise<void> | void;
}

interface ConfirmModalProps {
  request: ConfirmRequest;
  onClose: () => void;
}

export function ConfirmModal({ request, onClose }: ConfirmModalProps) {
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleConfirm = async () => {
    if (pending) return;
    setPending(true);
    setError(null);
    try {
      await request.onConfirm();
      onClose();
    } catch (e) {
      setError(errText(e));
      setPending(false);
    }
  };

  const confirmClass =
    request.tone === 'danger' ? 'btn btn-danger' : request.tone === 'warning' ? 'btn btn-warn' : 'btn btn-primary';

  return (
    <Modal
      title={request.title}
      size="sm"
      onClose={onClose}
      closeDisabled={pending}
      footer={
        <>
          <button type="button" className="btn btn-outline" onClick={onClose} disabled={pending}>
            取消
          </button>
          <button type="button" className={confirmClass} onClick={handleConfirm} disabled={pending}>
            {pending && <Loader2 size={16} className="spin" />}
            {pending ? '正在处理…' : request.confirmLabel}
          </button>
        </>
      }
    >
      <div className={cx('confirm-body', `confirm-${request.tone}`)}>{request.body}</div>
      {error && (
        <div className="form-error" role="alert">
          <AlertCircle size={15} />
          <span>{error}</span>
        </div>
      )}
    </Modal>
  );
}
