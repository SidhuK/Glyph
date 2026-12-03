import { isHistoryTransaction } from "@tiptap/pm/history";
import type { Transaction } from "@tiptap/pm/state";
import { Mapping, ReplaceStep } from "@tiptap/pm/transform";

function replacesWholeDocument(tr: Transaction): boolean {
	return tr.steps.some(
		(step, index) =>
			step instanceof ReplaceStep && step.from === 0 && step.to === tr.docs[index]?.content.size,
	);
}

export function isUserDocumentEdit(transactions: readonly Transaction[]): boolean {
	if (!transactions.some((tr) => tr.docChanged)) return false;
	return !transactions.some((tr) => isHistoryTransaction(tr) || replacesWholeDocument(tr));
}

export function composedMapping(transactions: readonly Transaction[]): Mapping {
	const mapping = new Mapping();
	for (const tr of transactions) mapping.appendMapping(tr.mapping);
	return mapping;
}
