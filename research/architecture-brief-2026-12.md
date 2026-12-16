# Runes — Research and Architecture Update

We have established several new research directions for Runes. Review the existing repository, specifications, experimental results, and research documentation before implementing changes. Preserve all existing research findings and working configurations.

## 1. Continuous Spatial Regions

Introduce an experimental architecture in which independently seeded grids can be arranged into a continuous spatial region.

Terminology:

- Cell: An individual spatial position containing a symbol.
- Grid: An independently seeded spatial arrangement of symbols.
- Region: A continuous spatial arrangement of adjacent grids.

For example, nine 9×9 grids arranged in a 3×3 configuration form a continuous 27×27 region containing 729 cells and nine instances of each of the 81 alphabet symbols.

Movement operates across the entire region. Constituent grid boundaries do not interrupt movement or trigger flanking. Flanking occurs along the applicable finite row, column, or diagonal of the complete region.

Preserve the existing Runes movement mechanism. Do not substitute toroidal coordinate wrapping for flanking.

The starting grid identifies the initial occurrence of a plaintext symbol. The ending grid and ciphertext symbol, or an exact destination coordinate, identify the endpoint for decryption.

Decryption reverses the movement instructions in reverse hop order.

Support experimentation with different region dimensions, grid seeds, starting-grid selection, movement distances, direction schedules, and hop counts.

## 2. Positional Bias Research

Continue investigating the positional and symbol-return biases identified in previous experiments.

Distinguish between:

- Returning to the original cell.
- Returning to the original symbol.
- Destination-cell distribution.
- Destination-symbol distribution.

Evaluate continuous regions using the existing distinguishing attacks and compare results against previous configurations.

Do not assume that increasing spatial dimensions necessarily improves security.

## 3. Orthogonal Movement Experiment

Investigate an optional final horizontal and vertical displacement using independently and uniformly selected offsets covering the corresponding spatial dimensions.

Evaluate its mathematical properties and its effect on the previously identified positional biases.

Treat this as an independent experimental mechanism rather than an automatic modification of the default profile.

## 4. Symbolic Encoding

Document the proposed experimental symbolic encoding layer inspired by the original Jacket Cipher's early computerized implementations.

Potential mechanisms include:

- Multi-character linguistic tokens such as sh, th, ch, ng, str, and spr.
- Variable tokenization.
- Multiple representations of plaintext tokens.
- Dummy symbols.
- Padding.

Preserve reversibility and investigate the effects of these mechanisms independently.

Maintain the objective of a compact, display-friendly ciphertext alphabet, even when the underlying spatial environment is substantially larger.

## 5. Manually Scalable Cryptography

Runes is now also an experimental case study for a proposed cryptographic classification: Manually Scalable Cryptography (MSC).

A manually scalable cipher is a parameterizable cryptographic construction possessing at least one configuration suitable for practical human execution without electronic computation, whose fundamental transformation mechanisms remain invariant under computational expansion.

The proposed classification distinguishes computational scalability from cryptographic scalability.

Computational scalability concerns expansion beyond practical human limitations. Cryptographic scalability concerns measurable security improvements resulting from that expansion.

Membership in the proposed classification does not independently establish security.

The research should investigate whether and under what conditions a human-executable cipher can be computationally expanded into a secure modern cryptographic construction.

Potential historical and contemporary precedents include Hill, Solitaire, ElsieFour, LS47, and Sniph. These require further literature review.

## 6. Research Documentation

Preserve a reproducible record of:

- Experimental configurations and hypotheses.
- Mathematical analysis.
- Test vectors.
- Attack methodologies.
- Identified vulnerabilities.
- Proposed mitigations.
- Comparative results.
- Failed experiments.
- Performance measurements.

Test mechanisms independently before evaluating their combined effects.

Do not overwrite existing experimental results or silently replace existing architectures. Maintain the original Jacket Cipher and existing Runes configurations as historical and experimental baselines.

The eventual research paper will propose the MSC classification and investigate cryptographic scalability using the Jacket Cipher and Runes as a case study.

For now, reconcile these developments with the existing repository and produce an implementation and research plan before making substantial architectural changes.