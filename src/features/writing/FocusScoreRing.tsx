import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import {
  getFocusRingVisible,
  subscribeFocusRingVisible,
} from "../../preferences/focusRingVisibleStore";
import {
  getFocusLiveSnapshot,
  subscribeFocusLive,
} from "./writingFocusTracker";

const SIZE = 28;
const STROKE = 3;
const RADIUS = (SIZE - STROKE) / 2;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;
const TICK_MS = 250;

/** Module-level live focus pulse for the Writing workspace toolbar. */
export function FocusScoreRing() {
  const t = useT();
  const [visible, setVisible] = useState(() => getFocusRingVisible());
  const [score, setScore] = useState(() => getFocusLiveSnapshot().score);

  useEffect(() => subscribeFocusRingVisible(setVisible), []);

  useEffect(() => {
    if (!visible) {
      return;
    }
    const refresh = () => {
      setScore(getFocusLiveSnapshot().score);
    };
    refresh();
    const unsubscribe = subscribeFocusLive(refresh);
    const timer = window.setInterval(refresh, TICK_MS);
    return () => {
      unsubscribe();
      window.clearInterval(timer);
    };
  }, [visible]);

  if (!visible) {
    return null;
  }

  const offset = CIRCUMFERENCE * (1 - Math.min(100, Math.max(0, score)) / 100);
  const label = t("writing.focusRing.aria", { score: String(score) });

  return (
    <div className="focus-score-ring" aria-label={label} role="status">
      <svg
        className="focus-score-ring__svg"
        width={SIZE}
        height={SIZE}
        viewBox={`0 0 ${SIZE} ${SIZE}`}
        aria-hidden="true"
      >
        <circle
          className="focus-score-ring__track"
          cx={SIZE / 2}
          cy={SIZE / 2}
          r={RADIUS}
          fill="none"
          strokeWidth={STROKE}
        />
        <circle
          className="focus-score-ring__value"
          cx={SIZE / 2}
          cy={SIZE / 2}
          r={RADIUS}
          fill="none"
          strokeWidth={STROKE}
          strokeDasharray={CIRCUMFERENCE}
          strokeDashoffset={offset}
          strokeLinecap="round"
          transform={`rotate(-90 ${SIZE / 2} ${SIZE / 2})`}
        />
      </svg>
      <span className="focus-score-ring__score" aria-hidden="true">
        {score}
      </span>
    </div>
  );
}
