# 08-34: ItemsRepeater ViewManager focus pinning

Port of `ViewManager::UpdateFocusedElement`, `OnFocusChanged`, `EnsureEventSubscriptions`,
`MoveFocusFromClearedIndex` and `FindFocusCandidate` (winui@14364e6c
`src/controls/dev/Repeater/ViewManager.cpp:198-306, 945-1013`) into
`crates/uno-element/src/repeater/view_manager.rs`.

## Cleared index is -1 on the element-factory path (kept as upstream)

`ClearElementToElementFactory` calls `virtInfo->MoveOwnershipToElementFactory()` (which sets
`m_index = -1`) and only afterwards reads `virtInfo->Index()` to pass to
`MoveFocusFromClearedIndex` (ViewManager.cpp:198-203). Uno's `ViewManager.mux.cs:147, 203` does
the same. So when the focused element is recycled to the element factory, `FindFocusCandidate`
searches from index -1 and picks the first realised element, not the neighbour of the removed
item. The animator path (`ClearElementToAnimator`) reads the index before the move and is not
affected.

The port keeps WinUI's behaviour. Two upstream rows encode the intended neighbour behaviour and
are `[Ignore]`d in Uno (Issue 1018) for exactly this reason:

| Row | Upstream expectation | WinUI/Uno (and the port) |
|-----|----------------------|--------------------------|
| `ValidateFocusMoveOnElementCleared` / `...WithUniqueIds`, "last element deleted" step | index 2, content "3" | index 0, content "1" |
| `CanReuseElementsDuringUniqueIdReset`, final focus check | the new element at index 1 | the element at index 0 |

Every other step of those rows, and `CanPinFocusedElements`, `CanChangeFocusAfterUniqueIdReset`
and `RepeaterTests.VerifyFocusedItemIsRecycledOnCollectionReset`, assert the upstream values.

## Other test adaptations

- `CanPinFocusedElements` checks item 1.1 against `innerRepeaters[0]`, which is not its parent
  (`GetElementIndex` returns -1 for it in WinUI too). The port checks it against its own repeater.
- Upstream's mock factory maps by element index (`RepeaterTestHooks.GetElementFactoryElementIndex`);
  the test mock's `ByIndex` behaviour resolves the index through the owner's `ItemsSourceView`.
- `CustomItemsSource.Remove(index, 2)` raises one Remove for the range; `ItemCollection` raises one
  per item. The focus result is the same.
- Upstream hosts the repeaters in a ScrollViewer through `SetupRepeater`; the ported rows host them
  directly in the test root (the focus logic does not depend on the scroller).
