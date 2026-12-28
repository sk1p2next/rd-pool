import { Modal } from './Modal';

interface HelpModalProps {
  onClose: () => void;
}

export function HelpModal({ onClose }: HelpModalProps) {
  return (
    <Modal
      title="使用说明"
      subtitle="了解空闲判定原理、一键连接的凭据处理方式与导入格式。"
      size="lg"
      onClose={onClose}
      footer={
        <button type="button" className="btn btn-primary" onClick={onClose}>
          知道了
        </button>
      }
    >
      <div className="help-sections">
        <section className="help-section">
          <h3>1. 空闲状态是怎么判断的</h3>
          <ol className="help-list">
            <li>
              <strong>端口探测：</strong>先尝试连接目标机器的 TCP 3389 端口。连接失败会显示“离线”，并区分超时与拒绝连接。
            </li>
            <li>
              <strong>会话查询：</strong>端口可达后，使用你填写的用户名和密码调用 Windows 远程桌面会话 API（与 <code>qwinsta /server</code> 同源）读取登录会话，无需在跳板机上安装任何程序。
            </li>
            <li>
              <strong>判定结果：</strong>没有活动、已连接或已断开的用户会话时显示“空闲”；检测到任意用户会话（含已断开但未注销的会话）时显示“使用中”，并列出会话账号与类型。
            </li>
            <li>
              <strong>待确认：</strong>如果目标 RPC 不可达、账号无权查询会话或凭据无法通过验证，状态会显示“待确认”并给出原因。此时可点击“仍要连接”，在确认提示后打开远程桌面。
            </li>
          </ol>
        </section>

        <section className="help-section">
          <h3>2. 让空闲检测生效的网络与账号条件</h3>
          <ul className="help-list">
            <li>跳板机已开启远程桌面（TCP 3389 可访问）。</li>
            <li>
              客户端到跳板机放行 RPC 相关端口：TCP 135 与动态 RPC 端口范围，或已启用对应的“远程服务管理 / WMI”防火墙规则。
            </li>
            <li>
              填写的账号在跳板机上具有查询会话的权限（通常是本地管理员或域管理员）。普通账号可能只能查询自己的会话，会显示“待确认”。
            </li>
            <li>
              用户名约定：本地账号可只填 <code>Administrator</code>（或 <code>.\Administrator</code>）；域账号请填写 <code>DOMAIN\用户名</code> 或 <code>用户名@域</code>。
            </li>
          </ul>
        </section>

        <section className="help-section">
          <h3>3. 一键连接如何自动登录</h3>
          <ul className="help-list">
            <li>点击空闲机器的“连接”后，RD Pool 会把账号密码临时写入当前用户的 Windows 凭据管理器（目标为 <code>TERMSRV/&lt;IP&gt;</code>），随后启动系统自带的 <code>mstsc.exe</code>，无需再次输入密码。</li>
            <li>远程桌面窗口关闭后，RD Pool 会自动清理这条临时凭据；如果该位置原本已有凭据，会恢复原值。</li>
            <li>退出 RD Pool 时也会清理所有由它写入的临时凭据；若应用被强制结束进程，可在 Windows 凭据管理器中手动删除对应的 <code>TERMSRV/&lt;IP&gt;</code> 条目。</li>
            <li>同一台机器在本机已打开远程桌面时，列表会标记“本机连接中”，避免重复打开。</li>
          </ul>
        </section>

        <section className="help-section">
          <h3>4. 导入格式速查</h3>
          <div className="help-code-grid">
            <div>
              <div className="help-code-label">CSV（带表头，列顺序不限）</div>
              <pre>{`ip,username,password,name,remark
192.0.2.10,Administrator,Example-Pass-01,研发跳板 A,示例数据`}</pre>
            </div>
            <div>
              <div className="help-code-label">TXT（空白分隔，每行一台）</div>
              <pre>{`# IP 用户名 密码 [名称] [备注]
192.0.2.10 Administrator Example-Pass-01 研发跳板A 示例数据`}</pre>
            </div>
            <div>
              <div className="help-code-label">JSON（对象数组）</div>
              <pre>{`[
  {"ip":"192.0.2.10","username":"Administrator",
   "password":"Example-Pass-01","name":"研发跳板 A"}
]`}</pre>
            </div>
          </div>
          <p className="help-note">
            无表头 CSV 按 IP、用户名、密码、名称、备注 顺序解析；支持 UTF-8 与 GBK 编码。重复 IP 在导入时可选择跳过或覆盖；文件内重复的 IP 只保留第一条。
          </p>
        </section>

        <section className="help-section">
          <h3>5. 凭据安全</h3>
          <ul className="help-list">
            <li>机器密码使用 Windows DPAPI（当前用户范围 + 应用熵）加密后保存在本机应用数据目录，不随机器列表导出，也不会回显到界面。</li>
            <li>加密数据与当前 Windows 账户绑定：换账户或换电脑后无法解密，需要重新设置密码。</li>
            <li>导入用的原始 CSV / JSON / TXT 文件仍包含明文密码，导入完成后建议妥善保管或删除。</li>
            <li>远程桌面连接本身使用系统 mstsc 与凭据管理器，RD Pool 不会截获或代理你的远程会话。</li>
          </ul>
        </section>
      </div>
    </Modal>
  );
}
