---
phase: quick-261231-uhp
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - TOOLCHAIN.md
autonomous: true
must_haves:
  truths:
    - "No file of the repository names the folder of the owner's Windows account that 15 files had"
---

# Quick task 261231-uhp: A neutral user folder in 15 files

<objective>
15 files name the user folder of a Windows account in a path. The repository is public. Replace that part of the path with `%USERPROFILE%`, or with `~` in paths with forward slashes. Change nothing else.
</objective>

<tasks>
<task type="auto">
  <name>Task 1: Replace the folder</name>
  <files>TOOLCHAIN.md, 14 older files under .planning</files>
  <action>Replace the start of each path up to the account name. Leave the names of people who accepted an exception as they are: they are records.</action>
  <verify>A search for the account name finds nothing, and the diff has as many lines removed as added.</verify>
  <done>The 25 places in 15 files are neutral.</done>
</task>
</tasks>
