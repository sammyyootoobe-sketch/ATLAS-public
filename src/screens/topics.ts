// Every topic for GCSE subjects, by exam board (Lessons overhaul, 13 Dec). Pick from these or type your own.
// Required practicals are AQA Combined Science: Trilogy's 21 (aqa.org.uk/8464, section 8; the separate-science
// ones, thermal insulation and light in physics etc., are left out because Trilogy doesn't need them).
export type TopicGroup = { group: string; topics: string[]; practicals?: boolean };

export const TOPICS: Record<string, TopicGroup[]> = {
  maths: [
    { group: "Number", topics: ["Place value and rounding", "Negative numbers", "Factors, multiples and primes", "HCF and LCM", "Fractions", "Decimals", "Percentages", "Percentage change and reverse percentages", "Compound interest and depreciation", "Powers and roots", "Laws of indices", "Standard form", "Surds", "Recurring decimals to fractions", "Bounds and error intervals", "Estimation"] },
    { group: "Algebra", topics: ["Simplifying expressions", "Expanding brackets", "Factorising", "Factorising quadratics", "Solving linear equations", "Rearranging formulae", "Linear inequalities", "Sequences and nth term", "Straight-line graphs (y = mx + c)", "Parallel and perpendicular lines", "Simultaneous equations", "Solving quadratics", "Completing the square", "Quadratic formula", "Quadratic graphs and turning points", "Cubic and reciprocal graphs", "Functions and inverse functions", "Algebraic proof", "Iteration", "Equation of a circle", "Gradients and areas under graphs"] },
    { group: "Ratio, proportion and rates", topics: ["Ratio", "Direct and inverse proportion", "Speed, distance and time", "Density, mass and volume", "Pressure, force and area", "Best buys", "Growth and decay"] },
    { group: "Geometry and measures", topics: ["Angles and parallel lines", "Angles in polygons", "Area and perimeter", "Circles: area and circumference", "Arcs and sectors", "Volume and surface area", "Pythagoras' theorem", "Trigonometry (SOH CAH TOA)", "Exact trig values", "Sine and cosine rules", "Area of a triangle (½ab sin C)", "3D Pythagoras and trigonometry", "Transformations", "Congruence and similarity", "Constructions and loci", "Bearings", "Circle theorems", "Vectors"] },
    { group: "Probability", topics: ["Basic probability", "Relative frequency", "Venn diagrams", "Tree diagrams", "Conditional probability", "Combined events and sample spaces"] },
    { group: "Statistics", topics: ["Averages and range", "Averages from frequency tables", "Charts and graphs", "Scatter graphs and correlation", "Cumulative frequency and box plots", "Histograms", "Sampling"] },
  ],
  science: [
    { group: "Biology 1: Cell biology", topics: ["Cell structure", "Microscopy and magnification", "Cell division and mitosis", "Stem cells", "Diffusion", "Osmosis", "Active transport"] },
    { group: "Biology 2: Organisation", topics: ["Enzymes", "The digestive system", "The heart and blood vessels", "Blood", "Coronary heart disease", "Health and disease", "Cancer", "Plant tissues and organs", "Transpiration and translocation"] },
    { group: "Biology 3: Infection and response", topics: ["Communicable diseases", "Viral, bacterial, fungal and protist diseases", "Human defence systems", "Vaccination", "Antibiotics and painkillers", "Discovery and development of drugs"] },
    { group: "Biology 4: Bioenergetics", topics: ["Photosynthesis", "Rate of photosynthesis", "Uses of glucose", "Aerobic and anaerobic respiration", "Response to exercise", "Metabolism"] },
    { group: "Biology 5: Homeostasis and response", topics: ["Homeostasis", "The nervous system and reflexes", "Hormones and the endocrine system", "Control of blood glucose and diabetes", "Hormones in human reproduction", "Contraception", "Using hormones to treat infertility", "Negative feedback: adrenaline and thyroxine"] },
    { group: "Biology 6: Inheritance, variation and evolution", topics: ["Sexual and asexual reproduction", "Meiosis", "DNA and the genome", "Genetic inheritance and Punnett squares", "Inherited disorders", "Sex determination", "Variation", "Evolution and natural selection", "Selective breeding", "Genetic engineering", "Evolution evidence: fossils and antibiotic resistance", "Classification"] },
    { group: "Biology 7: Ecology", topics: ["Communities and interdependence", "Abiotic and biotic factors", "Adaptations", "Food chains and feeding relationships", "Sampling with quadrats and transects", "Carbon and water cycles", "Biodiversity", "Waste management and pollution", "Land use and deforestation", "Global warming", "Maintaining biodiversity"] },
    { group: "Chemistry 8: Atomic structure and the periodic table", topics: ["Atoms, elements and compounds", "Mixtures and separating them", "History of the atom", "Protons, neutrons and electrons", "Isotopes and relative atomic mass", "Electronic structure", "The periodic table", "Metals and non-metals", "Group 0", "Group 1", "Group 7"] },
    { group: "Chemistry 9: Bonding, structure and properties", topics: ["Ionic bonding", "Covalent bonding", "Metallic bonding", "States of matter", "Giant covalent structures", "Diamond, graphite and graphene", "Fullerenes", "Properties of metals and alloys"] },
    { group: "Chemistry 10: Quantitative chemistry", topics: ["Conservation of mass", "Relative formula mass", "Moles", "Reacting masses", "Limiting reactants", "Concentration of solutions"] },
    { group: "Chemistry 11: Chemical changes", topics: ["Reactivity series", "Extraction of metals", "Oxidation and reduction", "Reactions of acids", "Making salts", "pH and neutralisation", "Strong and weak acids", "Electrolysis", "Electrolysis of aqueous solutions"] },
    { group: "Chemistry 12: Energy changes", topics: ["Exothermic and endothermic reactions", "Reaction profiles", "Bond energies"] },
    { group: "Chemistry 13: Rate and extent of chemical change", topics: ["Rate of reaction", "Factors affecting rate", "Collision theory", "Catalysts", "Reversible reactions", "Dynamic equilibrium and Le Chatelier"] },
    { group: "Chemistry 14: Organic chemistry", topics: ["Crude oil and hydrocarbons", "Alkanes", "Fractional distillation", "Combustion", "Cracking and alkenes"] },
    { group: "Chemistry 15: Chemical analysis", topics: ["Pure substances and formulations", "Chromatography", "Tests for gases"] },
    { group: "Chemistry 16: The atmosphere", topics: ["The Earth's early atmosphere", "Greenhouse gases", "Climate change", "Carbon footprint", "Atmospheric pollutants"] },
    { group: "Chemistry 17: Using resources", topics: ["Finite and renewable resources", "Potable water", "Waste water treatment", "Phytomining and bioleaching", "Life cycle assessments", "Reduce, reuse, recycle"] },
    { group: "Physics 18: Energy", topics: ["Energy stores and systems", "Kinetic and gravitational potential energy", "Elastic potential energy", "Specific heat capacity", "Power", "Conservation and dissipation of energy", "Efficiency", "Energy resources"] },
    { group: "Physics 19: Electricity", topics: ["Circuit symbols", "Current, potential difference and resistance", "Series and parallel circuits", "I-V characteristics", "Domestic electricity", "Electrical power", "Energy transfers in appliances", "The National Grid"] },
    { group: "Physics 20: Particle model of matter", topics: ["Density", "Changes of state", "Internal energy", "Specific latent heat", "Particle motion in gases and pressure"] },
    { group: "Physics 21: Atomic structure", topics: ["The structure of the atom", "Development of the atomic model", "Radioactive decay", "Alpha, beta and gamma radiation", "Nuclear equations", "Half-life", "Contamination and irradiation"] },
    { group: "Physics 22: Forces", topics: ["Scalars and vectors", "Contact and non-contact forces", "Weight, mass and gravity", "Resultant forces", "Work done", "Forces and elasticity (Hooke's law)", "Distance, displacement, speed and velocity", "Distance-time graphs", "Acceleration and velocity-time graphs", "Newton's laws", "Stopping distances", "Momentum"] },
    { group: "Physics 23: Waves", topics: ["Transverse and longitudinal waves", "Properties of waves", "Electromagnetic waves", "Uses and dangers of EM waves"] },
    { group: "Physics 24: Magnetism and electromagnetism", topics: ["Magnets and magnetic fields", "Electromagnetism", "The motor effect (Fleming's left-hand rule)", "Electric motors"] },
    { group: "Required practicals: Biology", practicals: true, topics: ["RP1 Microscopy", "RP2 Osmosis", "RP3 Food tests", "RP4 Enzymes (amylase and pH)", "RP5 Photosynthesis (light intensity)", "RP6 Reaction time", "RP7 Field investigations (quadrats)"] },
    { group: "Required practicals: Chemistry", practicals: true, topics: ["RP8 Making salts", "RP9 Electrolysis", "RP10 Temperature changes", "RP11 Rates of reaction", "RP12 Chromatography", "RP13 Water purification"] },
    { group: "Required practicals: Physics", practicals: true, topics: ["RP14 Specific heat capacity", "RP15 Resistance", "RP16 I-V characteristics", "RP17 Density", "RP18 Force and extension", "RP19 Acceleration", "RP20 Waves", "RP21 Infrared radiation and absorption"] },
  ],
  "english-lang": [
    { group: "Paper 1: Explorations in creative reading and writing", topics: ["Q1 Listing information", "Q2 Language analysis", "Q3 Structure analysis", "Q4 Evaluating a statement", "Q5 Descriptive writing", "Q5 Narrative writing"] },
    { group: "Paper 2: Writers' viewpoints and perspectives", topics: ["Q1 True or false statements", "Q2 Summarising two sources", "Q3 Language analysis", "Q4 Comparing writers' viewpoints", "Q5 Writing to argue or persuade"] },
    { group: "Skills", topics: ["Language techniques", "Structural techniques", "Spelling, punctuation and grammar", "Sentence variety for effect", "Planning and timing in the exam"] },
  ],
  "english-lit": [
    { group: "Modern text", topics: ["An Inspector Calls: plot and structure", "An Inspector Calls: characters", "An Inspector Calls: themes", "An Inspector Calls: context", "An Inspector Calls: key quotations", "Blood Brothers", "Lord of the Flies", "Animal Farm"] },
    { group: "Shakespeare", topics: ["Macbeth", "Romeo and Juliet", "The Tempest", "Much Ado About Nothing", "The Merchant of Venice", "Julius Caesar"] },
    { group: "19th-century novel", topics: ["A Christmas Carol", "The Strange Case of Dr Jekyll and Mr Hyde", "Great Expectations", "Frankenstein", "Jane Eyre", "Pride and Prejudice", "The Sign of Four"] },
    { group: "Poetry", topics: ["Power and Conflict poems", "Love and Relationships poems", "Comparing two anthology poems", "Unseen poetry", "Comparing unseen poems"] },
    { group: "Skills", topics: ["Essay structure", "Embedding quotations", "Writing about context", "Analysing writers' methods"] },
  ],
  computing: [
    { group: "1.1 Systems architecture", topics: ["Purpose of the CPU and fetch-execute cycle", "CPU components (ALU, CU, cache, registers)", "Von Neumann architecture", "CPU performance (clock speed, cache, cores)", "Embedded systems"] },
    { group: "1.2 Memory and storage", topics: ["RAM and ROM", "Virtual memory", "Secondary storage (magnetic, optical, solid state)", "Units of data", "Binary to denary", "Binary addition and overflow", "Binary shifts", "Hexadecimal", "Characters (ASCII and Unicode)", "Images (pixels, colour depth, resolution)", "Sound (sample rate, bit depth)", "Compression (lossy and lossless)"] },
    { group: "1.3 Networks, connections and protocols", topics: ["LANs and WANs", "Factors affecting network performance", "Client-server and peer-to-peer", "Network hardware", "The Internet, DNS, hosting and the cloud", "Star and mesh topologies", "Wired and wireless (Wi-Fi, Ethernet, encryption)", "IP and MAC addressing", "Standards and protocols (TCP/IP, HTTP, FTP, email)", "Layers"] },
    { group: "1.4 Network security", topics: ["Forms of attack (malware, phishing, brute force, DoS, SQL injection)", "Preventing vulnerabilities (firewalls, encryption, penetration testing)"] },
    { group: "1.5 Systems software", topics: ["Operating systems", "Utility software"] },
    { group: "1.6 Ethical, legal, cultural and environmental impacts", topics: ["Ethical, cultural and environmental issues", "Legislation (Data Protection, Computer Misuse, Copyright)", "Open source and proprietary software"] },
    { group: "2.1 Algorithms", topics: ["Computational thinking (abstraction, decomposition, algorithmic thinking)", "Flowcharts and pseudocode", "Trace tables", "Linear and binary search", "Bubble sort", "Merge sort", "Insertion sort"] },
    { group: "2.2 Programming fundamentals", topics: ["Variables, constants, inputs and outputs", "Sequence, selection and iteration", "Operators (arithmetic, comparison, Boolean)", "Data types and casting", "String manipulation", "File handling", "Arrays (1D and 2D)", "SQL", "Subprograms (functions and procedures)", "Random numbers"] },
    { group: "2.3 Producing robust programs", topics: ["Defensive design and input validation", "Maintainability", "Testing (iterative, final, test data)", "Syntax and logic errors"] },
    { group: "2.4 Boolean logic", topics: ["Logic gates (AND, OR, NOT)", "Truth tables", "Logic circuits and expressions"] },
    { group: "2.5 Languages and IDEs", topics: ["High-level and low-level languages", "Compilers and interpreters", "IDE features"] },
  ],
  electronics: [
    { group: "Component 1: Discovering Electronics", topics: ["Electronic systems and sub-systems", "Circuit concepts (current, voltage, resistance, power)", "Resistors, colour codes and E24", "Series and parallel resistors", "Voltage dividers", "LDRs and thermistors in sensing circuits", "Switches and switch bounce", "Transistor and MOSFET switching", "Diodes, LEDs and current-limiting resistors", "Logic gates", "Truth tables and Boolean algebra", "NAND-gate equivalents", "Combinational logic design"] },
    { group: "Component 2: Application of Electronics", topics: ["Op-amp comparators", "Inverting and non-inverting amplifiers", "Monostables", "Astables and the 555 timer", "Clock pulses", "D-type flip-flops", "Counters", "BCD and 7-segment displays", "Interfacing digital to analogue", "Relays, motors and output devices", "Microcontrollers and flowcharts", "Control systems"] },
    { group: "Practical skills", practicals: true, topics: ["Using a multimeter", "Breadboarding and testing a circuit", "Fault-finding a circuit", "Soldering and PCB safety"] },
  ],
  photography: [
    { group: "Camera skills", topics: ["Exposure triangle (aperture, shutter speed, ISO)", "Depth of field", "Shutter speed and motion", "White balance", "Focusing", "Manual mode"] },
    { group: "Composition and light", topics: ["Rule of thirds", "Leading lines", "Framing and viewpoint", "Natural light", "Studio lighting", "Colour and mood"] },
    { group: "Editing and presentation", topics: ["Editing basics (crop, levels, curves)", "Black and white conversion", "Photomontage and layering", "Presenting a final outcome"] },
    { group: "The assessment", topics: ["The four assessment objectives (AO1-AO4)", "Researching a photographer", "Annotating your work", "Developing ideas and experimenting", "Planning the externally set assignment"] },
  ],
};

/** A topic picked from a practicals group. */
export const isPractical = (subject: string, topic: string) =>
  (TOPICS[subject] ?? []).some((g) => g.practicals && g.topics.includes(topic)) || /^RP\d+ |required practical/i.test(topic);
