/** Three black-and-white scenes cycling 1 → 2 → 3, then again. */
export function WelcomeHeroLoop() {
  return (
    <div className="hero-loop relative aspect-[4/3] w-full overflow-hidden rounded-2xl border border-zinc-200 bg-white">
      <svg
        className="absolute inset-0 h-full w-full"
        viewBox="0 0 560 420"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        role="img"
        aria-label="ERP, single source of truth, and machine attention — looping"
      >
        <g className="hero-scene hero-scene-1">
          <text x="28" y="36" className="hero-label">
            01  ERP · CRM · apps
          </text>
          {["CRM", "Ops", "HR", "Portal", "Tools"].map((label, i) => (
            <g key={label}>
              <rect x="28" y={64 + i * 52} width="132" height="40" rx="8" className="hero-stroke" />
              <text x="94" y={88 + i * 52} textAnchor="middle" className="hero-text">
                {label}
              </text>
            </g>
          ))}
          <path
            d="M160 84 C220 84, 240 200, 280 210"
            className="hero-stroke hero-draw"
          />
          <path
            d="M160 292 C220 292, 240 230, 280 220"
            className="hero-stroke hero-draw"
          />
          <rect x="248" y="150" width="120" height="120" rx="16" className="hero-stroke" />
          <circle cx="308" cy="196" r="18" className="hero-stroke" />
          <text x="308" y="238" textAnchor="middle" className="hero-text">
            Engine
          </text>
          <rect x="400" y="92" width="132" height="88" rx="10" className="hero-stroke" />
          <text x="466" y="142" textAnchor="middle" className="hero-text">
            People
          </text>
          <rect x="400" y="220" width="132" height="88" rx="10" className="hero-stroke" />
          <text x="466" y="270" textAnchor="middle" className="hero-text">
            Agents
          </text>
          <path d="M368 180 H400" className="hero-stroke hero-draw" />
          <path d="M368 250 H400" className="hero-stroke hero-draw" />
        </g>

        <g className="hero-scene hero-scene-2">
          <text x="28" y="36" className="hero-label">
            02  Single source of truth
          </text>
          {["CRM", "ERP", "Finance", "Docs"].map((label, i) => (
            <g key={label}>
              <rect x="28" y={72 + i * 64} width="140" height="44" rx="8" className="hero-stroke" />
              <text x="98" y={98 + i * 64} textAnchor="middle" className="hero-text">
                {label}
              </text>
              <path
                d={`M168 ${94 + i * 64} C220 ${94 + i * 64}, 240 210, 268 210`}
                className="hero-stroke hero-draw"
              />
            </g>
          ))}
          <rect x="268" y="140" width="140" height="140" rx="16" className="hero-stroke" />
          <text x="338" y="200" textAnchor="middle" className="hero-text">
            One plane
          </text>
          <text x="338" y="224" textAnchor="middle" className="hero-text">
            SSOT
          </text>
          <path d="M408 210 H448" className="hero-stroke hero-draw" />
          <rect x="448" y="92" width="84" height="56" rx="8" className="hero-stroke" />
          <text x="490" y="124" textAnchor="middle" className="hero-text">
            API
          </text>
          <rect x="448" y="168" width="84" height="56" rx="8" className="hero-stroke" />
          <text x="490" y="200" textAnchor="middle" className="hero-text">
            MCP
          </text>
          <rect x="448" y="244" width="84" height="56" rx="8" className="hero-stroke" />
          <text x="490" y="276" textAnchor="middle" className="hero-text">
            Chat
          </text>
        </g>

        <g className="hero-scene hero-scene-3">
          <text x="28" y="36" className="hero-label">
            03  Machine attention
          </text>
          <circle cx="280" cy="210" r="28" className="hero-stroke" />
          <circle cx="280" cy="210" r="70" className="hero-stroke hero-pulse" />
          <circle cx="280" cy="210" r="120" className="hero-stroke hero-pulse hero-pulse-2" />
          <text x="280" y="214" textAnchor="middle" className="hero-text">
            Watch
          </text>
          <rect x="48" y="168" width="100" height="48" rx="8" className="hero-stroke" />
          <text x="98" y="196" textAnchor="middle" className="hero-text">
            Areas
          </text>
          <path d="M148 192 H210" className="hero-stroke hero-draw" />
          <rect x="400" y="92" width="120" height="56" rx="8" className="hero-stroke" />
          <text x="460" y="124" textAnchor="middle" className="hero-text">
            Leadership
          </text>
          <rect x="400" y="268" width="120" height="56" rx="8" className="hero-stroke" />
          <text x="460" y="300" textAnchor="middle" className="hero-text">
            Operations
          </text>
          <path d="M340 190 C360 160, 380 130, 400 120" className="hero-stroke hero-draw" />
          <path d="M340 230 C360 260, 380 290, 400 296" className="hero-stroke hero-draw" />
        </g>
      </svg>
    </div>
  );
}
