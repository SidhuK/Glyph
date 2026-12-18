import { useCallback, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { prefersReducedMotion } from "../lib/motionPreferences";

const INVALID_NAME_SHAKE = [
	{ translate: "0 0" },
	{ translate: "-4px 0" },
	{ translate: "4px 0" },
	{ translate: "-2.5px 0" },
	{ translate: "2.5px 0" },
	{ translate: "-1px 0" },
	{ translate: "0 0" },
];
const INVALID_NAME_SHAKE_MS = 240;

interface InlineRenameInputProps {
	initialValue: string;
	className: string;
	placeholder: string;
	containPointerEvents?: boolean;
	onCommit: (value: string) => boolean | Promise<boolean>;
	onCancel: () => void;
}

function baseNameLength(value: string): number {
	const dot = value.lastIndexOf(".");
	return dot > 0 ? dot : value.length;
}

function selectBaseName(input: HTMLInputElement) {
	input.setSelectionRange(0, baseNameLength(input.value));
}

function stopEvent(event: { preventDefault: () => void; stopPropagation: () => void }) {
	event.preventDefault();
	event.stopPropagation();
}

export function InlineRenameInput({
	initialValue,
	className,
	placeholder,
	containPointerEvents = false,
	onCommit,
	onCancel,
}: InlineRenameInputProps) {
	const { t } = useTranslation("shell");
	const [value, setValue] = useState(initialValue);
	const [sweeping, setSweeping] = useState(true);
	const [invalid, setInvalid] = useState(false);
	const submittedRef = useRef(false);
	const focusInput = useCallback((input: HTMLInputElement | null) => {
		if (!input) return;
		input.focus();
		selectBaseName(input);
	}, []);

	const rejectName = (input: HTMLInputElement) => {
		setInvalid(true);
		if (prefersReducedMotion()) return;
		input.animate(INVALID_NAME_SHAKE, { duration: INVALID_NAME_SHAKE_MS, easing: "ease-out" });
	};

	const commit = async () => {
		if (submittedRef.current) return;
		submittedRef.current = true;
		try {
			const committed = await onCommit(value);
			if (!committed) submittedRef.current = false;
		} catch (error) {
			submittedRef.current = false;
			console.error("Failed to commit inline rename", error);
		}
	};

	const nameIsInvalid = value.includes("/");

	return (
		<span className="inlineRenameField">
			<input
				ref={focusInput}
				className={className}
				value={value}
				placeholder={placeholder}
				spellCheck={false}
				aria-invalid={invalid || undefined}
				data-sweeping={sweeping ? "true" : undefined}
				onFocus={(event) => selectBaseName(event.currentTarget)}
				onChange={(event) => {
					setValue(event.target.value);
					setSweeping(false);
					setInvalid(false);
				}}
				onMouseDown={containPointerEvents ? stopEvent : undefined}
				onClick={containPointerEvents ? stopEvent : undefined}
				onBlur={() => {
					if (nameIsInvalid) {
						submittedRef.current = true;
						onCancel();
						return;
					}
					void commit();
				}}
				onKeyDown={(event) => {
					if (event.key === "Enter") {
						if (event.nativeEvent.isComposing) return;
						event.preventDefault();
						if (nameIsInvalid) {
							rejectName(event.currentTarget);
							return;
						}
						void commit();
						return;
					}
					if (event.key === "Escape") {
						event.preventDefault();
						submittedRef.current = true;
						onCancel();
					}
				}}
			/>
			{sweeping ? (
				<span
					className="inlineRenameSweep"
					aria-hidden="true"
					onAnimationEnd={() => setSweeping(false)}
				>
					{value.slice(0, baseNameLength(value))}
				</span>
			) : null}
			{invalid ? (
				<span className="inlineRenameError" role="alert">
					{t("fileTree.invalidName")}
				</span>
			) : null}
		</span>
	);
}
