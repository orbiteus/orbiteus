const BLUE = "#2563eb";
const VIOLET = "#7c3aed";
const GREEN = "#059669";

type CardProps = {
  x: number;
  y: number;
  w?: number;
  h?: number;
  title: string;
  sub?: string;
  accent: string;
};

function Card({ x, y, w = 132, h = 46, title, sub, accent }: CardProps) {
  return (
    <g>
      <rect x={x} y={y} width={w} height={h} rx="10" fill="#ffffff" stroke="#e4e4e7" />
      <rect x={x} y={y} width="4" height={h} rx="2" fill={accent} />
      <text
        x={x + w / 2 + 2}
        y={sub ? y + h / 2 - 4 : y + h / 2 + 5}
        textAnchor="middle"
        className="hero-text"
      >
        {title}
      </text>
      {sub ? (
        <text x={x + w / 2 + 2} y={y + h / 2 + 12} textAnchor="middle" className="hero-sub">
          {sub}
        </text>
      ) : null}
    </g>
  );
}

function Hub({
  x,
  y,
  accent,
  title,
  line,
}: {
  x: number;
  y: number;
  accent: string;
  title: string;
  line: string;
}) {
  const w = 168;
  const h = 152;
  return (
    <g>
      <rect x={x} y={y} width={w} height={h} rx="14" fill="#fafafa" stroke={accent} strokeWidth="1.7" />
      <circle cx={x + w / 2} cy={y + 42} r="20" fill={accent} fillOpacity="0.12" />
      <circle cx={x + w / 2} cy={y + 42} r="7" fill={accent} />
      <text x={x + w / 2} y={y + 78} textAnchor="middle" className="hero-text">
        {title}
      </text>
      <line x1={x + 28} y1={y + 92} x2={x + w - 28} y2={y + 92} stroke={accent} strokeOpacity="0.25" />
      <text x={x + w / 2} y={y + 118} textAnchor="middle" className="hero-sub">
        {line}
      </text>
    </g>
  );
}

function Flow({
  d,
  color,
  delay = "0s",
  duration = "3.2s",
}: {
  d: string;
  color: string;
  delay?: string;
  duration?: string;
}) {
  return (
    <g>
      <path d={d} fill="none" stroke={color} strokeOpacity="0.14" strokeWidth="7" strokeLinecap="round" />
      <path d={d} fill="none" stroke={color} strokeOpacity="0.4" strokeWidth="1.4" strokeLinecap="round" />
      <path
        d={d}
        fill="none"
        stroke={color}
        strokeWidth="2.4"
        strokeLinecap="round"
        className="hero-current"
        style={{ animationDelay: delay, animationDuration: duration }}
      />
      <circle r="3.6" fill={color} className="hero-packet">
        <animateMotion dur={duration} begin={delay} repeatCount="indefinite" path={d} rotate="auto" />
      </circle>
    </g>
  );
}

/** Three architecture scenes. Colour rides the edges like current, 01 → 02 → 03. */
export function WelcomeHeroLoop() {
  return (
    <div className="hero-loop relative aspect-[3/2] w-full overflow-hidden rounded-2xl border border-zinc-200 bg-[radial-gradient(120%_80%_at_100%_0%,#f4f4f5_0%,#ffffff_55%)]">
      <svg
        className="absolute inset-0 h-full w-full"
        viewBox="0 0 720 480"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        role="img"
        aria-label="ERP, single source of truth, and machine attention — looping"
      >
        <defs>
          <pattern id="hero-grid" width="24" height="24" patternUnits="userSpaceOnUse">
            <path d="M24 0 H0 V24" fill="none" stroke="#e4e4e7" strokeWidth="0.6" />
          </pattern>
        </defs>
        <rect width="720" height="480" fill="url(#hero-grid)" opacity="0.45" />

        <g className="hero-scene hero-scene-1">
          <rect x="0" y="0" width="4" height="480" fill={BLUE} />
          <text x="28" y="34" className="hero-label">
            01  ERP · CRM · apps
          </text>
          <text x="28" y="54" className="hero-kicker">
            Modules you build
          </text>
          <text x="548" y="54" className="hero-kicker">
            How the work runs
          </text>
          {(
            [
              ["CRM", 72],
              ["Operations", 128],
              ["HR", 184],
              ["Portals", 240],
              ["Internal tools", 296],
            ] as const
          ).map(([title, y], i) => (
            <g key={title}>
              <Card x={28} y={y} title={title} accent={BLUE} />
              <Flow
                d={`M160 ${y + 23} C 230 ${y + 23}, 250 230, 276 240`}
                color={BLUE}
                delay={`${0.15 * i}s`}
                duration="3.6s"
              />
            </g>
          ))}
          <Hub x={276} y={164} accent={BLUE} title="Engine" line="Login · audit · agents" />
          <Flow d="M444 212 H 548" color={BLUE} delay="0.4s" duration="2.6s" />
          <Flow d="M444 268 H 548" color={BLUE} delay="0.9s" duration="2.6s" />
          <Card x={548} y={168} w={144} h={64} title="People" sub="Hand-built screens" accent={BLUE} />
          <Card x={548} y={248} w={144} h={64} title="Agents" sub="Same rules, audited" accent={BLUE} />
        </g>

        <g className="hero-scene hero-scene-2">
          <rect x="0" y="0" width="4" height="480" fill={VIOLET} />
          <text x="28" y="34" className="hero-label">
            02  Single source of truth
          </text>
          <text x="28" y="54" className="hero-kicker">
            Your company
          </text>
          <text x="548" y="54" className="hero-kicker">
            Assistants
          </text>
          {(
            [
              ["CRM", 70],
              ["ERP", 126],
              ["Finance", 182],
              ["Helpdesk", 238],
              ["Documents", 294],
            ] as const
          ).map(([title, y], i) => (
            <g key={title}>
              <Card x={28} y={y} title={title} accent={VIOLET} />
              <Flow
                d={`M160 ${y + 23} C 228 ${y + 23}, 248 232, 276 240`}
                color={VIOLET}
                delay={`${0.12 * i}s`}
                duration="3.8s"
              />
            </g>
          ))}
          <Hub x={276} y={164} accent={VIOLET} title="Engine" line="SSOT · unify · act" />
          <Flow d="M444 240 H 548" color={VIOLET} delay="0.3s" duration="2.8s" />
          <Card x={548} y={118} w={144} h={56} title="API" sub="Same objects" accent={VIOLET} />
          <Card x={548} y={192} w={144} h={56} title="MCP" sub="Same permissions" accent={VIOLET} />
          <Card x={548} y={266} w={144} h={56} title="Chat" sub="Same audit" accent={VIOLET} />
          <Flow d="M620 174 V 192" color={VIOLET} delay="0.6s" duration="2.2s" />
          <Flow d="M620 248 V 266" color={VIOLET} delay="1s" duration="2.2s" />
        </g>

        <g className="hero-scene hero-scene-3">
          <rect x="0" y="0" width="4" height="480" fill={GREEN} />
          <text x="28" y="34" className="hero-label">
            03  Machine attention
          </text>
          <text x="28" y="54" className="hero-kicker">
            Human attention
          </text>
          <text x="520" y="54" className="hero-kicker">
            While the business moves
          </text>
          {(
            [
              ["Wait to notice", 88],
              ["Pull a report", 160],
              ["Monthly pack", 232],
              ["Exceptions hide", 304],
            ] as const
          ).map(([title, y], i) => (
            <g key={title}>
              <Card x={28} y={y} w={148} title={title} accent={GREEN} />
              <Flow
                d={`M176 ${y + 23} C 236 ${y + 23}, 256 232, 276 240`}
                color={GREEN}
                delay={`${0.18 * i}s`}
                duration="4s"
              />
            </g>
          ))}
          <circle cx={360} cy={240} r="72" fill="none" stroke={GREEN} strokeWidth="1" strokeOpacity="0.28">
            <animate attributeName="r" values="72;124" dur="4.8s" repeatCount="indefinite" />
            <animate attributeName="stroke-opacity" values="0.32;0" dur="4.8s" repeatCount="indefinite" />
          </circle>
          <circle cx={360} cy={240} r="72" fill="none" stroke={GREEN} strokeWidth="1" strokeOpacity="0.28">
            <animate attributeName="r" values="72;124" dur="4.8s" begin="1.6s" repeatCount="indefinite" />
            <animate attributeName="stroke-opacity" values="0.32;0" dur="4.8s" begin="1.6s" repeatCount="indefinite" />
          </circle>
          <Hub x={276} y={164} accent={GREEN} title="Watch" line="Areas you define" />
          <Flow d="M444 212 C 490 180, 520 150, 548 140" color={GREEN} delay="0.4s" duration="3.2s" />
          <Flow d="M444 268 C 490 300, 520 330, 548 340" color={GREEN} delay="0.9s" duration="3.2s" />
          <Card x={548} y={108} w={144} h={64} title="Signals" sub="Live, not lagging" accent={GREEN} />
          <Card x={548} y={308} w={144} h={64} title="Leadership" sub="Act while it moves" accent={GREEN} />
        </g>
      </svg>
    </div>
  );
}
