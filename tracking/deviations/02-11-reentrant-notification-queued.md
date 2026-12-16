kind: ordering
files: crates/uno-element/src/observable_vector.rs
upstream: uno@2644c82a6f src/Uno.Foundation/Collections/Internal/ObservableVector.cs:92
reason: Uno's RaiseVectorChanged invokes the handler list synchronously (re-entrant), and WinUI's DOCollection raises DependencyObject_OnCollectionChanged synchronously too. The Rust vector queues a mutation raised during dispatch on a per-vector pending list and drains it after the outer notification finishes, so observers are never re-entered while a snapshot is being iterated and no borrow is held across the callout.
evidence: crates/uno-element/tests/collections.rs#reentrant_observer_removes_self_and_appends and #reentrant_mutation_notification_waits_for_outer_dispatch assert the nested append is delivered after the outer dispatch and the removed observer does not receive it.
