/**
 * file: ui/shared/split.tsx
 * importable: yes
 *
 * description: A line between two panels that changes their width by mouse or keyboard.
 */

const STEP = 24;

type Props = {
  label: string;
  width: number;
  min: number;
  max: number;
  side: "left" | "right";
  onWidth: (width: number) => void;
};

/** Changes the width of the panel on the given side of the line. */
export function Split({ label, width, min, max, side, onWidth }: Props) {
  const sign = side === "left" ? 1 : -1;
  const set = (value: number) => onWidth(Math.round(Math.min(max, Math.max(min, value))));
  return (
    // biome-ignore lint/a11y/useSemanticElements: a horizontal rule cannot take the focus or a value
    <div
      className="split"
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={width}
      aria-valuemin={min}
      aria-valuemax={max}
      tabIndex={0}
      onKeyDown={(event) => {
        const step = { ArrowLeft: -STEP, ArrowRight: STEP }[event.key];
        if (step) set(width + step * sign);
      }}
      onPointerDown={(event) => {
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);
        const start = event.clientX;
        const line = event.currentTarget;
        line.onpointermove = (move) => set(width + (move.clientX - start) * sign);
        line.onlostpointercapture = () => {
          line.onpointermove = null;
        };
      }}
    />
  );
}
