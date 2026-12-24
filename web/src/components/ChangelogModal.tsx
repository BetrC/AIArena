import { useState } from 'react';
import { Check, Copy, Sparkles, X } from 'lucide-react';
import { copyTextToClipboard } from './BotDrawer';

export const LATEST_CHANGELOG_VERSION = 'v1.9';

interface ChangelogEntry {
  version: string;
  title: string;
  tag?: string;
  items: string[];
}

const CHANGELOG_ENTRIES: ChangelogEntry[] = [
  {
    version: 'v1.9',
    title: 'ABI v4 全量战场视野 · 加速度惯性移动 · Dash 强行变向',
    tag: '最新',
    items: [
      '升级 ABI v4（100% 兼容旧版 v2/v3 Bot）：向玩家 AI 全量暴露敌机速度/武器/等级/瞄准角/护盾/蓄力/连杀/卫星状态、所有子弹类型/伤害/百分比伤害/半径/AOE、8 根移动立柱速度、4 个星云、黑洞/火海漩涡及动态热区迁移预警',
      '移动物理升级为纯加速度模型（v = v + a·dt）：玩家控方向即可全额加速，整体提升并放缓血量速度上限（100 血 354 px/s，4000 血 220 px/s，保底 200 px/s）',
      'Dash 冲刺支持瞬间强行改变速度方向，直接清除反方向惯性实现急停变向躲弹',
      '配合惯性移动同步下调战机碰撞伤害约 50% 并将碰撞冷却延长至 0.50s，近身缠斗不再轻易擦碰暴毙',
      '豪华空投大幅加码：补刀直奖 60→180（附 5s 免税）、原地爆装晶核 360→620（总值 800 能量）且必掉 2~3 把随机武器；同步强化武器击中星芒/冲击波特效并新增顶部「跳字」开关',
    ],
  },
  {
    version: 'v1.8',
    title: '战斗平衡重调 · 大幅降衰减 · 高能破甲增伤 · 击杀赏金升级',
    items: [
      '高能自然衰减大幅降低约 85%：起征点从 260 提高至 400（400 以下零衰减），2000 分衰减由 18.8/s 降至 2.2/s，4000 分由 55.3/s 降至 7.0/s，脱战不再疯狂掉分',
      '全面提升攻击伤害并引入「高能破甲」：所有攻击基础伤害 +25%，且对能量 > 400 的目标每高出 1000 能量额外附加 +8% 承伤（破甲倍率上限 2x，综合最高 2.5x），保护低血新手的同时让高分大佬更易被集火击杀',
      '大幅提高击杀与助攻奖励：击杀直奖提升至 80~380（65 + 0.35×峰值），原地爆落晶核提升至 60~450，终结连杀赏金提升至 80~360，助攻直奖提升至 +30',
      '武器射速与弹速平衡：大幅强化星轨狙击（弹速 1180→1850、CD 1.05→0.78~0.62s、弹体更粗射程更远）与穿透钻头，加快迫击炮/榴弹/集束射速，小幅回调追踪与弹跳台球射速',
    ],
  },
  {
    version: 'v1.7',
    title: '活地图大改版 · 动态高能区 · 移动立柱 · 永久武器与每日赛季',
    items: [
      '高价值中心区每 75~110 秒随机迁移位置（提前 8 秒虚线金圈预警），彻底打破中场定点蹲坑固化',
      '6 根金属立柱改为自动漂移巡航（碰边/互撞平滑反弹），掩体与弹道实时变化',
      '武器拾取后改为永久生效（阵亡重生恢复默认炮，阵亡时掉落所持特殊武器），完成全 17 款武器永久化平衡与黑洞/火海/星雷场上数量上限',
      '新增战机非队友碰撞伤害与 Juicy 冲击波反弹、弹跳台球打人连弹、以及每日北京时间 24:00 结算重置与近 7 天历史霸主榜',
    ],
  },
  {
    version: 'v1.6',
    title: '机动强化 · 3 款新范围超武 · 丝滑渲染与超低带宽',
    items: [
      '基础移速小幅提升（+15.5%），闪避（Dash）持续时间与爆发距离强化约 +47%，走位躲弹更灵动',
      '新增 3 款范围伤害武器（共 17 款）：15 星陨迫击炮（慢速高爆大范围、有 0.35s 最小引爆距离）、16 震荡脉冲（近身 360° 强击退 + 清轻弹、不穿掩体）、17 裂变火海（无吸力持续灼烧封锁区）',
      '修复环绕护盾球 10Hz 抖动问题，升级为 60~144 FPS 连续插值；全面优化手机竖屏/横屏布局与触屏单指拖动、双指缩放',
      'WebSocket 升级为纯二进制 + 视野裁剪（AOI）增量协议，单人实时带宽压降至 ~5~8 KB/s，标题栏实时展示在线人数与带宽',
    ],
  },
  {
    version: 'v1.5',
    title: '发育滚雪球全面升级 · 连杀超神 · 规则一键同步',
    items: [
      '大幅降低高能衰减税（起征点 120 → 260，600 能衰减降 7 倍），且击杀或助攻后进入 5 秒「战斗免税期」（暂停衰减），以战养战可轻松冲击 1600+ 解锁 Lv.5 终极武器',
      '能量豆产量与含金量随在线人数动态扩产（48 人局可达 3.5x 补豆速度与 1.75x 单豆价值），告别多人混战僧多粥少',
      '全武器开火耗能大幅下调约 65%~70%（脉冲炮 5 → 1.5，重炮 18 → 6），持续对射不再自己打空血',
      '新增「连杀超神」滚雪球（3/6/10 连杀叠加最高 1.75x 击杀奖、-45% 火耗、+40% 吃豆 + 烈焰光环与榜单火焰标）与「终结赏金」（终结连杀大佬直奖 +60~260 额外能量）',
      '新增实时规则直链 /api/rules 与一键复制规则/AI 同步指令，规则更新后无需重新下载整套开发包',
    ],
  },
  {
    version: 'v1.4.1',
    title: '原地无损换脑 · 个人排名高亮 · 一键复制修复',
    items: [
      '更新 AI 策略支持原地无损热更：上传新版 .wasm 或 .rs 源码后不再强制重生，当前坐标、能量、手持武器与 K/D/A 全部保留，下一帧立刻由新算法接管',
      '排行榜固定展示前 10 名；若你的 AI 排在前 10 之外会自动显示在底部的「我的排名」栏，并以专属金色样式高亮',
      '修复局域网 HTTP 环境下复制密钥无反应的问题，并新增「战机 ID」与「战场数字 ID」一键复制按钮',
    ],
  },
  {
    version: 'v1.4',
    title: '14 款进化武器 · 击杀直奖 · 豪华空投',
    items: [
      '新增 10 款场景随机武器（共 14 款）：回旋光刃、裂变集束、连锁电弧、穿透钻头、电磁脉冲（可清敌弹）、弹跳台球、极速加特林、定时星雷、引力黑洞、吸血光矛',
      '全武器支持 5 级能量进化（Lv.1 ~ Lv.5）：能量达到 200 / 450 / 900 / 1600 逐级质变；默认脉冲炮在 Lv.5 解锁三联炮',
      '新增击杀能量直奖：按死者近 8 秒峰值能量直接入账 55 ~ 260 能量（存活助攻 +20），同时原地爆落高能晶核',
      '中圈金豆刷新提速约 3 倍，空投宝箱提速至每 25 秒一轮（补刀 +60、爆装 360 金豆 + 75% 概率爆出 1~2 把武器）',
    ],
  },
  {
    version: 'v1.3',
    title: '6400 超大星域 · 体型封顶 · 无损热更',
    items: [
      '战场扩大至 6400 × 6400，中圈高能核心与 6 根反弹棱柱、4 片隐身星云同步拉开战术纵深',
      '体型半径平滑封顶 64px（能量无上限），并新增蓄力重炮/狙击 6% 目标能量穿甲，告别大球堵死中心',
      '服务端支持实时状态快照与无损重启恢复，升级玩法不重置现役战机位置、能量与 K/D/A',
    ],
  },
  {
    version: 'v1.2',
    title: '高能 Boss 进化 · 算力耗时榜 · 首批武器',
    items: [
      '新增高能 Boss 成长：160 / 260 / 520 能量解锁 1~3 颗自动挡弹轨道卫星，≥ 350 解锁双联炮，吸豆磁力随能量放大',
      '排行榜置顶左上角，展示完整 K/D/A 与单帧决策平均耗时（μs）',
      '上线 ABI v3 协议与首批 4 款武器，向下兼容老版 v2 AI',
    ],
  },
  {
    version: 'v1.1',
    title: '双机协同 · 云编译免装环境 · 地形与空投',
    items: [
      '每人限额 2 台 AI（支持满额替换），视野提供 bot_id 与 is_ally 队友标识，支持双机配合战术',
      '支持直接上传 .rs 源码云编译及 Win/Mac 一键免环境编译脚本，新增 10 款战机外观与 12 种霓虹色',
      '加入 6 根子弹镜面反弹棱柱、4 片电子隐身星云与定时星核空投宝箱',
    ],
  },
];

interface Props {
  open: boolean;
  onClose: () => void;
}

export function ChangelogModal({ open, onClose }: Props) {
  const [copied, setCopied] = useState(false);

  if (!open) return null;

  const handleCopyRules = async () => {
    try {
      const res = await fetch('/api/rules');
      if (!res.ok) return;
      const text = await res.text();
      if (await copyTextToClipboard(text)) {
        setCopied(true);
        window.setTimeout(() => setCopied(false), 1800);
      }
    } catch {
      // ignore transient network errors
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/70 backdrop-blur-sm p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-lg max-h-[82vh] flex flex-col rounded-2xl bg-slate-950/95 border border-sky-400/30 shadow-[0_0_50px_rgba(0,240,255,0.22)] overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between px-5 py-4 border-b border-slate-800/80">
          <div className="flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-cyan-400" />
            <h2 className="text-base font-bold tracking-wide text-slate-100">战场更新日志</h2>
            <span className="px-2 py-0.5 rounded-full text-[11px] font-mono bg-cyan-500/15 border border-cyan-400/35 text-cyan-300">
              {LATEST_CHANGELOG_VERSION}
            </span>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800/80 transition cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto px-5 py-4 space-y-4">
          {CHANGELOG_ENTRIES.map((entry) => (
            <div
              key={entry.version}
              className="p-3.5 rounded-xl bg-slate-900/75 border border-slate-800/90 space-y-2"
            >
              <div className="flex items-center gap-2">
                <span className="px-2 py-0.5 rounded-md bg-cyan-500/20 border border-cyan-400/40 text-cyan-300 font-mono text-xs font-bold">
                  {entry.version}
                </span>
                <span className="text-xs font-bold text-slate-100">{entry.title}</span>
                {entry.tag && (
                  <span className="ml-auto px-1.5 py-0.5 rounded bg-amber-400/20 border border-amber-300/40 text-amber-300 text-[10px] font-bold">
                    {entry.tag}
                  </span>
                )}
              </div>
              <ul className="space-y-1.5 text-xs text-slate-300 leading-relaxed pl-3 list-disc marker:text-cyan-400/70">
                {entry.items.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            </div>
          ))}
        </div>

        <div className="flex items-center justify-between gap-2 px-5 py-3 border-t border-slate-800/80 bg-slate-900/50">
          <a
            href="/api/rules"
            target="_blank"
            rel="noreferrer"
            className="text-[11px] font-mono text-sky-400 hover:underline"
          >
            打开实时规则 /api/rules
          </a>
          <button
            type="button"
            onClick={() => void handleCopyRules()}
            className="px-3 py-1.5 rounded-lg bg-cyan-500/20 hover:bg-cyan-500/30 border border-cyan-400/40 text-cyan-200 text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
          >
            {copied ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5" />}
            {copied ? '已复制最新规则' : '一键复制最新规则给 AI'}
          </button>
        </div>
      </div>
    </div>
  );
}
