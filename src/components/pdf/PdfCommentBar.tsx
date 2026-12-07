import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Comment01Icon } from "@hugeicons/core-free-icons";
import { useTranslation } from "react-i18next";
import { isImeComposing } from "../../lib/imeComposition";
import styles from "./PdfReaderPane.module.css";

interface PdfCommentBarProps {
	highlight: { id: string; comment: string };
	onSave: (text: string) => void;
}

export function PdfCommentBar({ highlight, onSave }: PdfCommentBarProps) {
	const { t } = useTranslation("shell");
	return (
		<form
			className={styles.commentBar}
			onSubmit={(event) => {
				event.preventDefault();
				const value = new FormData(event.currentTarget).get("comment");
				onSave(typeof value === "string" ? value : "");
			}}
		>
			<HugeiconsIcon icon={Comment01Icon} size={14} />
			<textarea
				key={highlight.id}
				rows={1}
				name="comment"
				className={styles.commentInput}
				defaultValue={highlight.comment}
				placeholder={t("pdf.commentPlaceholder")}
				aria-label={t("pdf.commentLabel")}
				onBlur={(event) => onSave(event.currentTarget.value)}
				onKeyDown={(event) => {
					event.stopPropagation();
					if (event.key !== "Enter" || event.shiftKey || isImeComposing(event)) return;
					event.preventDefault();
					event.currentTarget.form?.requestSubmit();
				}}
			/>
		</form>
	);
}
