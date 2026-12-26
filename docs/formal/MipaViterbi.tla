---------------------------- MODULE MipaViterbi ----------------------------
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS N, K, Gaps, MaxGapBarrier  \* N >= 0, K = 5, MaxGapBarrier = 220 (scaled x100)
ASSUME N \in Nat /\ K = 5 /\ Len(Gaps) = IF N > 0 THEN N - 1 ELSE 0

VARIABLES j, dpValid, backptr, phase, partition

TypeOK ==
    /\ j \in 0..N
    /\ phase \in {"dp", "reconstruct", "done"}
    /\ \A i \in 1..j : backptr[i] \in 0..(i - 1)

HardBarrierRespected ==
    phase = "done" =>
        \A r \in 1..Len(partition) :
            LET seg == partition[r] IN
            \A idx \in seg.start..(seg.end - 2) : Gaps[idx + 1] <= MaxGapBarrier

PartitionBijection ==
    phase = "done" =>
        /\ (N = 0 => Len(partition) = 0)
        /\ (N > 0 =>
            /\ partition[1].start = 0
            /\ partition[Len(partition)].end = N
            /\ \A r \in 1..(Len(partition) - 1) : partition[r].end = partition[r + 1].start
            /\ \A r \in 1..Len(partition) :
                partition[r].end > partition[r].start /\ (partition[r].end - partition[r].start) <= K)

Liveness == <>(phase = "done")
=============================================================================
