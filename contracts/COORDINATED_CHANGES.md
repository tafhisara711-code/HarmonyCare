# Cross-Repository Contract Coordination

Classification: SHARED_ENGINEERING

Contract changes are atomic at the release-planning level even though the repositories are separate:

1. approve the normative documentation change in `harmonycare-engineering`;
2. assign a compatibility/version impact;
3. implement and test here;
4. run conformance and security review;
5. record which documentation and platform commits form the compatible pair;
6. release neither side as compatible until both gates pass.

No endpoint or schema field is created merely to fill this scaffold.
