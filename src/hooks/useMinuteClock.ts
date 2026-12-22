import { useQuery } from "@tanstack/react-query";

const MINUTE_MS = 60_000;

export function useMinuteClock(): number {
	return useQuery({
		queryKey: ["minute-clock"],
		queryFn: () => Date.now(),
		initialData: () => Date.now(),
		refetchInterval: MINUTE_MS,
	}).data;
}
