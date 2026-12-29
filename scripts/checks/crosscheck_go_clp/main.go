// Runs github.com/cpouldev/go-clp (Apache-2.0) on mixtures read from stdin and
// prints the hazards it derives. Opt-in cross-check helper; nothing from go-clp
// is vendored into this repository.
package main

import (
	"encoding/json"
	"fmt"
	"os"

	clp "github.com/cpouldev/go-clp"
)

type hazard struct {
	Class    string `json:"class"`
	Category string `json:"category"`
	MAcute   int    `json:"m_acute,omitempty"`
	MChronic int    `json:"m_chronic,omitempty"`
}

type component struct {
	Name    string   `json:"name"`
	Percent float64  `json:"percent"`
	Hazards []hazard `json:"hazards"`
}

type input struct {
	ID         string      `json:"id"`
	Components []component `json:"components"`
	// Kinematic viscosity at 40 C is at most 20.5 mm2/s.
	LowViscosity bool `json:"low_viscosity"`
}

type output struct {
	ID      string   `json:"id"`
	Hazards []hazard `json:"hazards"`
}

func main() {
	var cases []input
	if err := json.NewDecoder(os.Stdin).Decode(&cases); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	var out []output
	for _, c := range cases {
		var comps []clp.ClassComponent
		for _, k := range c.Components {
			cc := clp.ClassComponent{
				Name:                k.Name,
				ConcentrationPct:    k.Percent,
				ConcentrationLowPct: k.Percent,
			}
			for _, h := range k.Hazards {
				cc.Hazards = append(cc.Hazards, clp.ComponentHazard{
					Class: h.Class, Category: h.Category,
					MFactorAcute: h.MAcute, MFactorChronic: h.MChronic,
				})
				switch h.Class {
				case "Skin Sens.":
					cc.SkinSensCategory = h.Category
				case "Aquatic Acute":
					cc.AquaticAcuteCategory = h.Category
					cc.MAcute = h.MAcute
				case "Aquatic Chronic":
					cc.AquaticChronicCategory = h.Category
					cc.MChronic = h.MChronic
				}
			}
			comps = append(comps, cc)
		}
		res := clp.ClassifyMixture(comps, nil, c.LowViscosity)
		o := output{ID: c.ID}
		for _, h := range res.Hazards {
			o.Hazards = append(o.Hazards, hazard{Class: h.Class, Category: h.Category})
		}
		out = append(out, o)
	}
	_ = json.NewEncoder(os.Stdout).Encode(out)
}
