import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Tick02Icon } from "@hugeicons/core-free-icons";
import { useMemo } from "react";
import { previewLines } from "../app/allDocsPreviewLines";
import { MAX_LINES } from "./homeLayout";

export function HomeLines({ preview, cut }: { preview: string; cut: boolean }) {
	const lines = useMemo(() => previewLines(preview).slice(0, MAX_LINES), [preview]);
	return (
		<span className="homeLines" data-cut={cut ? "true" : undefined}>
			{lines.map((line) => (
				<span
					key={line.key}
					className={`homeLine is-${line.kind}`}
					data-checked={line.checked ? "true" : undefined}
				>
					{line.kind === "task" ? (
						<span className="homeCheck">
							{line.checked ? <HugeiconsIcon icon={Tick02Icon} size={9} strokeWidth={3} /> : null}
						</span>
					) : null}
					<span>{line.text}</span>
				</span>
			))}
		</span>
	);
}
