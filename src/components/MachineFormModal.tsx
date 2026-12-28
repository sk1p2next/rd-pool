import { useState, type FormEvent } from 'react';
import { AlertCircle, Eye, EyeOff, Loader2, Save } from 'lucide-react';
import { api, errText } from '../api';
import type { Machine } from '../types';
import { cx, isValidIpv4 } from '../utils';
import { Modal } from './Modal';

interface MachineFormModalProps {
  mode: 'add' | 'edit';
  machine?: Machine;
  onClose: () => void;
  onSaved: (machine: Machine) => void;
}

type FieldKey = 'name' | 'ip' | 'username' | 'password' | 'remark';
type FieldErrors = Partial<Record<FieldKey, string>>;

export function MachineFormModal({ mode, machine, onClose, onSaved }: MachineFormModalProps) {
  const isEdit = mode === 'edit' && Boolean(machine);
  const [name, setName] = useState(machine?.name ?? '');
  const [ip, setIp] = useState(machine?.ip ?? '');
  const [username, setUsername] = useState(machine?.username ?? '');
  const [password, setPassword] = useState('');
  const [remark, setRemark] = useState(machine?.remark ?? '');
  const [showPassword, setShowPassword] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [fieldErrors, setFieldErrors] = useState<FieldErrors>({});

  const validate = (): FieldErrors => {
    const errors: FieldErrors = {};
    const trimmedName = name.trim();
    const trimmedIp = ip.trim();
    const trimmedUsername = username.trim();
    const trimmedRemark = remark.trim();

    if (trimmedName.length > 60) errors.name = '名称不能超过 60 个字符';
    if (!trimmedIp) errors.ip = '请输入 IP 地址';
    else if (!isValidIpv4(trimmedIp)) errors.ip = 'IP 地址格式不正确（示例：192.0.2.10）';

    if (!trimmedUsername) errors.username = '请输入用户名';
    else if (trimmedUsername.length > 128) errors.username = '用户名不能超过 128 个字符';

    if (!isEdit && !password) {
      errors.password = '请输入密码';
    } else if (password && new TextEncoder().encode(password).length > 1024) {
      errors.password = '密码过长（最多 1024 字节）';
    }

    if (trimmedRemark.length > 200) errors.remark = '备注不能超过 200 个字符';
    return errors;
  };

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    if (submitting) return;
    const errors = validate();
    setFieldErrors(errors);
    if (Object.keys(errors).length > 0) return;

    setSubmitting(true);
    setError(null);
    try {
      const payload = {
        name: name.trim(),
        ip: ip.trim(),
        username: username.trim(),
        password,
        remark: remark.trim(),
      };
      const saved = isEdit && machine ? await api.updateMachine(machine.id, payload) : await api.addMachine(payload);
      onSaved(saved);
    } catch (e) {
      setError(errText(e));
      setSubmitting(false);
    }
  };

  const clearFieldError = (key: FieldKey) => {
    setFieldErrors((prev) => {
      if (!prev[key]) return prev;
      const next = { ...prev };
      delete next[key];
      return next;
    });
  };

  return (
    <Modal
      title={isEdit ? '编辑机器' : '添加机器'}
      subtitle={isEdit ? '修改机器信息或重置密码；IP 变更后会重新检测空闲状态。' : '手动录入一台 Windows 跳板机。'}
      size="md"
      onClose={onClose}
      closeDisabled={submitting}
      footer={
        <>
          <button type="button" className="btn btn-outline" onClick={onClose} disabled={submitting}>
            取消
          </button>
          <button type="submit" form="machine-form" className="btn btn-primary" disabled={submitting}>
            {submitting ? <Loader2 size={16} className="spin" /> : <Save size={16} />}
            {submitting ? '正在保存…' : isEdit ? '保存修改' : '添加机器'}
          </button>
        </>
      }
    >
      <form id="machine-form" className="form-grid" onSubmit={handleSubmit} noValidate>
        {error && (
          <div className="form-error field-full" role="alert">
            <AlertCircle size={15} />
            <span>{error}</span>
          </div>
        )}

        <div className="field">
          <label htmlFor="machine-name">
            名称 <span className="label-optional">可选</span>
          </label>
          <input
            id="machine-name"
            type="text"
            value={name}
            onChange={(event) => {
              setName(event.target.value);
              clearFieldError('name');
            }}
            placeholder="例如：研发跳板 A"
            maxLength={60}
            autoFocus
            autoComplete="off"
            className={cx(fieldErrors.name && 'invalid')}
          />
          {fieldErrors.name && <div className="field-error">{fieldErrors.name}</div>}
        </div>

        <div className="field">
          <label htmlFor="machine-ip">
            IP 地址 <span className="label-required">*</span>
          </label>
          <input
            id="machine-ip"
            type="text"
            value={ip}
            onChange={(event) => {
              setIp(event.target.value);
              clearFieldError('ip');
            }}
            placeholder="192.0.2.10"
            inputMode="decimal"
            autoComplete="off"
            spellCheck={false}
            className={cx('mono-input', fieldErrors.ip && 'invalid')}
          />
          {fieldErrors.ip && <div className="field-error">{fieldErrors.ip}</div>}
        </div>

        <div className="field">
          <label htmlFor="machine-username">
            用户名 <span className="label-required">*</span>
          </label>
          <input
            id="machine-username"
            type="text"
            value={username}
            onChange={(event) => {
              setUsername(event.target.value);
              clearFieldError('username');
            }}
            placeholder="Administrator"
            autoComplete="off"
            spellCheck={false}
            className={cx(fieldErrors.username && 'invalid')}
          />
          {fieldErrors.username ? (
            <div className="field-error">{fieldErrors.username}</div>
          ) : (
            <div className="field-hint">域账号写 DOMAIN\用户名 或 用户名@域；本地账号可只填用户名。</div>
          )}
        </div>

        <div className="field">
          <label htmlFor="machine-password">
            密码 {isEdit ? <span className="label-optional">留空表示不修改</span> : <span className="label-required">*</span>}
          </label>
          <div className="input-affix">
            <input
              id="machine-password"
              type={showPassword ? 'text' : 'password'}
              value={password}
              onChange={(event) => {
                setPassword(event.target.value);
                clearFieldError('password');
              }}
              placeholder={isEdit ? '输入新密码（可选）' : '输入登录密码'}
              autoComplete="new-password"
              spellCheck={false}
              className={cx(fieldErrors.password && 'invalid')}
            />
            <button
              type="button"
              className="input-affix-btn"
              aria-label={showPassword ? '隐藏密码' : '显示密码'}
              title={showPassword ? '隐藏密码' : '显示密码'}
              onClick={() => setShowPassword((v) => !v)}
            >
              {showPassword ? <EyeOff size={16} /> : <Eye size={16} />}
            </button>
          </div>
          {fieldErrors.password ? (
            <div className="field-error">{fieldErrors.password}</div>
          ) : (
            <div className="field-hint">
              {isEdit ? '已加密保存；出于安全考虑不回显，留空即保留原密码。' : '使用 Windows DPAPI 加密保存在本机，保存后不会回显。'}
            </div>
          )}
        </div>

        <div className="field field-full">
          <label htmlFor="machine-remark">
            备注 <span className="label-optional">可选</span>
          </label>
          <input
            id="machine-remark"
            type="text"
            value={remark}
            onChange={(event) => {
              setRemark(event.target.value);
              clearFieldError('remark');
            }}
            placeholder="例如：项目组、用途或机位说明"
            maxLength={200}
            autoComplete="off"
            className={cx(fieldErrors.remark && 'invalid')}
          />
          {fieldErrors.remark && <div className="field-error">{fieldErrors.remark}</div>}
        </div>
      </form>
    </Modal>
  );
}
